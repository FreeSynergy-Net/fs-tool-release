//! Pattern: Strategy (the same distinction over an enum of a crate made in two or more places; a heuristic, the reviewer confirms).
//!
//! The rule ("not every operator is bad"), in full in `judgement.rs`:
//! NEVER flagged: a match over a closed set in exactly one place (all matches in the enum's own impls are one place); a
//! test for one variant (`matches!(k, Kind::A)`); a fact an enum states about itself; comparisons (`==`, `<`).
//! FLAGGED: the same distinction (two or more variants named) in two or more places. A set that can grow is a reviewer's
//! reading (syntax cannot see it).
//! UNSURE: report only, an allow entry with one line of reason, an Opus reviewer decides.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::Visit;
use syn::{ImplItem, Item, TraitItem, Type};

use super::enum_identity::{Enums, Identity};
use super::implementations::type_name;
use super::judgement::is_fact;
use super::pattern_sites::{Matches, Named};
use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{AllowedName, CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::{Member, Repo, SourceFile};
use crate::syntax::{each_item, Scope};
use crate::uses::Uses;

/// AT-6: one distinction decided in several places.
pub struct OneDecisionPlace;

impl OneDecisionPlace {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("one-decision-place");
}

/// One item that matches an enum.
struct Use<'a> {
    file: &'a SourceFile,
    line: usize,
    item: String,
    /// Inside an impl of the enum itself.
    own: bool,
}

/// The variants of each enum of the crate named at one site.
fn distinguished(
    known: &Enums<'_>,
    uses: &Uses,
    at: &[String],
    own: Option<&Vec<String>>,
    names: Vec<Named>,
) -> BTreeMap<Identity, BTreeSet<String>> {
    let mut out: BTreeMap<Identity, BTreeSet<String>> = BTreeMap::new();
    for (path, variant) in names {
        // `Self::A` inside `impl Kind` is `Kind`
        let path = match (own, path.as_slice()) {
            (Some(owner), [only]) if only == "Self" => owner.clone(),
            _ => path,
        };
        if let Some(identity) = known.find(uses, at, &uses.expand_names(path)) {
            out.entry(identity).or_default().insert(variant);
        }
    }
    out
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
                                for (_, names) in &mut m.0 {
                                    names.retain(|(p, _)| {
                                        p.len() != 1 || p[0] != "Self" && p[0] != owner
                                    });
                                }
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
            let subject = own
                .clone()
                .and_then(|o| known.find(&uses, &scope.module, &uses.expand_names(o)));
            for (at, names) in matches.0 {
                let named = distinguished(&known, &uses, &scope.module, own.as_ref(), names);
                for (identity, variants) in named {
                    // a test for one variant is a comparison, not a decision
                    if variants.len() < 2 {
                        continue;
                    }
                    let own = subject.as_ref() == Some(&identity);
                    places.entry(identity).or_default().push(Use {
                        file,
                        line: at,
                        item: item.clone(),
                        own,
                    });
                }
            }
        });
    }
    for ((mut module, name), uses) in places {
        if allowed.excuse(&AllowedName(name.clone())).is_some() {
            continue;
        }
        module.push(name);
        let name = module.join("::");
        // every match in the enum's own impls together is one place
        let at: BTreeSet<_> = uses
            .iter()
            .map(|u| (!u.own).then(|| (u.file.path(), u.line)))
            .collect();
        if at.len() < 2 {
            continue;
        }
        let places = at.len();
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
                seen: Evidence(format!("enum {name} is matched in {places} places")),
            });
        }
    }
}

impl Check for OneDecisionPlace {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A distinction is decided in one place; the impls of the enum are one (a set that can grow is a reviewer's reading, syntax cannot see it; heuristic: blind for imported variants, glob-imported modules, `if let`, matches inside other macros, and a name two enums share that no `use` line settles).")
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
