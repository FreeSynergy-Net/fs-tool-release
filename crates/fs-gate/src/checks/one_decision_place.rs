//! Pattern: Strategy (the same distinction over an enum of a crate made in two or more places; a heuristic, the reviewer confirms).
//!
//! The rule ("not every operator is bad"), in full in `judgement.rs`:
//! NEVER flagged: a match over a closed set in exactly one place; a fact an enum states about itself (`is_*`, `has_*` on
//! `self`); comparisons (`==`, `<`).
//! FLAGGED: the same distinction in two or more places; a set that can grow (`#[non_exhaustive]`), even matched once.
//! UNSURE: report only, an allow entry with one line of reason, an Opus reviewer decides.

use std::collections::{BTreeMap, BTreeSet};

use syn::parse::{ParseStream, Parser};
use syn::visit::Visit;
use syn::{ImplItem, Item, Pat, Token, TraitItem, Type};

use super::enum_identity::{Enums, Identity};
use super::implementations::type_name;
use super::judgement::is_fact;
use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{AllowedName, CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::{Member, Repo, SourceFile};
use crate::syntax::{each_item, line, Scope};
use crate::uses::Uses;

/// AT-6: one distinction decided in several places.
pub struct OneDecisionPlace;

impl OneDecisionPlace {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("one-decision-place");
}

/// The type paths a pattern distinguishes (`a::Kind::A` = `a::Kind`; `::x` paths name another crate).
fn enums(pat: &Pat, out: &mut Vec<Vec<String>>) {
    let mut path = |p: &syn::Path| {
        if p.segments.len() >= 2 && p.leading_colon.is_none() {
            let mut names: Vec<String> = p.segments.iter().map(|s| s.ident.to_string()).collect();
            names.pop();
            out.push(names);
        }
    };
    match pat {
        Pat::Path(p) => path(&p.path),
        Pat::TupleStruct(p) => {
            path(&p.path);
            p.elems.iter().for_each(|e| enums(e, out));
        }
        Pat::Struct(p) => path(&p.path),
        Pat::Or(p) => p.cases.iter().for_each(|c| enums(c, out)),
        Pat::Tuple(p) => p.elems.iter().for_each(|e| enums(e, out)),
        Pat::Reference(p) => enums(&p.pat, out),
        Pat::Paren(p) => enums(&p.pat, out),
        Pat::Ident(p) => {
            if let Some((_, sub)) = &p.subpat {
                enums(sub, out);
            }
        }
        _ => {}
    }
}

/// `matches!(value, pattern [if guard])`, best effort.
fn matches_pattern(input: ParseStream<'_>) -> syn::Result<Pat> {
    input.parse::<syn::Expr>()?;
    input.parse::<Token![,]>()?;
    let pat = Pat::parse_multi_with_leading_vert(input)?;
    input.parse::<proc_macro2::TokenStream>()?;
    Ok(pat)
}

#[derive(Default)]
struct Matches(Vec<(Vec<String>, usize)>);

impl Matches {
    fn pattern(&mut self, pat: &Pat, at: usize) {
        let mut names = Vec::new();
        enums(pat, &mut names);
        self.0.extend(names.into_iter().map(|n| (n, at)));
    }
}

impl<'ast> Visit<'ast> for Matches {
    fn visit_expr_match(&mut self, m: &'ast syn::ExprMatch) {
        let at = line(m.match_token.span);
        m.arms.iter().for_each(|a| self.pattern(&a.pat, at));
        syn::visit::visit_expr_match(self, m);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        if m.path.is_ident("matches") {
            if let Ok(pat) = matches_pattern.parse2(m.tokens.clone()) {
                let at = m.path.segments.first().map_or(1, |s| line(s.ident.span()));
                self.pattern(&pat, at);
            }
        }
    }
}

/// One item that matches an enum.
struct Use<'a> {
    file: &'a SourceFile,
    line: usize,
    item: String,
}

/// The named items with code in them: functions, methods of impls and traits.
fn bodies<'a>(
    file: &'a SourceFile,
    see: &mut impl FnMut(&Scope, String, Option<Vec<String>>, Matches, &'a SourceFile),
) {
    each_item(file, &mut |scope, item| {
        if scope.test {
            return;
        }
        let mut one = |name: String, own: Option<Vec<String>>, run: &dyn Fn(&mut Matches)| {
            let mut m = Matches::default();
            run(&mut m);
            see(scope, scope.item(&name), own, m, file);
        };
        match item {
            Item::Fn(f) => one(f.sig.ident.to_string(), None, &|m| m.visit_block(&f.block)),
            Item::Impl(b) => {
                let owner = type_name(&b.self_ty);
                let path: Option<Vec<String>> = match &*b.self_ty {
                    Type::Path(p) => Some(
                        p.path
                            .segments
                            .iter()
                            .map(|s| s.ident.to_string())
                            .collect(),
                    ),
                    _ => None,
                };
                for i in &b.items {
                    if let ImplItem::Fn(f) = i {
                        let name = format!("{owner}::{}", f.sig.ident);
                        let fact = is_fact(&f.sig);
                        one(name, path.clone(), &|m| {
                            m.visit_block(&f.block);
                            if fact {
                                m.0.retain(|(p, _)| {
                                    p.len() != 1 || p[0] != "Self" && p[0] != owner
                                });
                            }
                        });
                    }
                }
            }
            Item::Trait(t) => {
                for i in &t.items {
                    if let TraitItem::Fn(f) = i {
                        if let Some(block) = &f.default {
                            let name = format!("{}::{}", t.ident, f.sig.ident);
                            one(name, None, &|m| m.visit_block(block));
                        }
                    }
                }
            }
            _ => {}
        }
    });
}

fn member_findings(member: &Member, allowed: &Allowed, found: &mut Vec<Finding>) {
    let known = Enums::of(member);
    let mut places: BTreeMap<Identity, Vec<Use<'_>>> = BTreeMap::new();
    for file in member.sources() {
        let uses = Uses::outside_tests(file);
        bodies(file, &mut |scope, item, own, matches, file| {
            for (path, at) in matches.0 {
                // `Self::A` inside `impl Kind` is `Kind`
                let path = match (&own, path.as_slice()) {
                    (Some(owner), [only]) if only == "Self" => owner.clone(),
                    _ => path,
                };
                let path = uses.expand_names(path);
                if let Some(identity) = known.find(&uses, &scope.module, &path) {
                    places.entry(identity).or_default().push(Use {
                        file,
                        line: at,
                        item: item.clone(),
                    });
                }
            }
        });
    }
    for (identity, uses) in places {
        let grows = known.grows(&identity);
        let (mut module, name) = identity;
        if allowed.excuse(&AllowedName(name.clone())).is_some() {
            continue;
        }
        module.push(name);
        let name = module.join("::");
        let at: BTreeSet<_> = uses.iter().map(|u| (u.file.path(), u.line)).collect();
        if at.len() < 2 && !grows {
            continue;
        }
        let places = at.len();
        let why = if places < 2 { " and can grow" } else { "" };
        for u in uses {
            found.push(Finding {
                place: Place {
                    krate: member.name().clone(),
                    item: ItemPath(format!("{name}@{}", u.item)),
                },
                spot: Spot {
                    file: u.file.path().clone(),
                    line: u.line,
                },
                seen: Evidence(format!("enum {name} is matched in {places} places{why}")),
            });
        }
    }
}

impl Check for OneDecisionPlace {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A distinction is decided in one place, and a set that can grow is no match at all (heuristic: blind for imported variants, glob-imported modules, `if let`, matches inside other macros, and a name two enums share that no `use` line settles).")
    }

    fn fix(&self) -> Fix {
        Fix("Put the variants behind one trait, or keep the single match.")
    }

    fn inspect(&self, repo: &Repo, allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            member_findings(member, allowed, &mut found);
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
