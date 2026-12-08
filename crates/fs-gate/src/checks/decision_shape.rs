//! Pattern: Strategy (a permission or policy answer written as a bare `bool` or as an own Allow/Deny enum, instead of a decision).
//!
//! The rule ("not every operator is bad"), in full in `judgement.rs`:
//! NEVER flagged: a fact an object states about itself (`is_empty`, `contains`, `==`, `<`), comparisons, arithmetic.
//! FLAGGED: a policy or permission answer another party acts on (`may_*`, `can_*`, `allows`, `allowed: bool`, `human_only: bool`).
//! UNSURE: report only, an allow entry with one line of reason, an Opus reviewer decides.

use syn::{Fields, FnArg, ImplItem, Item, Pat, Signature, TraitItem, Visibility};

use super::implementations::type_name;
use super::judgement::{answers_bool, is_bool, is_policy};
use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{AllowedName, CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::{Repo, SourceFile};
use crate::syntax::{each_item, is_test, line, Scope};

/// DC-12: decisions that do not use the decision standard.
pub struct DecisionShape;

impl DecisionShape {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("decision-shape");
}

/// Field and parameter names that are a permission answer.
const ANSWERS: [&str; 2] = ["allowed", "human_only"];

/// Variant names of a hand-written verdict; two of them make the shape.
const VERDICTS: [&str; 7] = [
    "Allow", "Allowed", "Deny", "Denied", "Keep", "Release", "Released",
];

/// What one file shows: (place, line, evidence).
struct Seen(Vec<(String, usize, String)>);

impl Seen {
    fn add(&mut self, item: String, at: usize, seen: String) {
        self.0.push((item, at, seen));
    }

    fn signature(&mut self, owner: &str, sig: &Signature) {
        let name = sig.ident.to_string();
        if is_policy(&name) && answers_bool(sig) {
            let seen = format!("fn {name} answers a permission with bool");
            self.add(format!("{owner}{name}->"), line(sig.ident.span()), seen);
        }
        for input in &sig.inputs {
            let FnArg::Typed(arg) = input else { continue };
            let Pat::Ident(i) = &*arg.pat else { continue };
            let param = i.ident.to_string();
            if ANSWERS.contains(&param.as_str()) && is_bool(&arg.ty) {
                let seen = format!("fn {name}: parameter {param} is a bare permission");
                self.add(format!("{owner}{name}#{param}"), line(i.ident.span()), seen);
            }
        }
    }

    fn fields(&mut self, owner: &str, fields: &Fields, public: bool) {
        for field in fields {
            let Some(ident) = &field.ident else { continue };
            let name = ident.to_string();
            let shown = public || matches!(field.vis, Visibility::Public(_));
            if shown && ANSWERS.contains(&name.as_str()) && is_bool(&field.ty) {
                let seen = format!("field {name} is a bare permission");
                self.add(format!("{owner}.{name}"), line(ident.span()), seen);
            }
        }
    }

    fn item(&mut self, scope: &Scope, item: &Item) {
        let public = |v: &Visibility| matches!(v, Visibility::Public(_));
        match item {
            Item::Fn(f) if public(&f.vis) => self.signature(&scope.item(""), &f.sig),
            Item::Trait(t) if public(&t.vis) => {
                let owner = format!("{}::", scope.item(&t.ident.to_string()));
                for i in &t.items {
                    if let TraitItem::Fn(f) = i {
                        self.signature(&owner, &f.sig);
                    }
                }
            }
            Item::Impl(b) if b.trait_.is_none() => {
                let owner = format!("{}::", scope.item(&type_name(&b.self_ty)));
                for i in &b.items {
                    if let ImplItem::Fn(f) = i {
                        if public(&f.vis) && !is_test(&f.attrs) {
                            self.signature(&owner, &f.sig);
                        }
                    }
                }
            }
            Item::Struct(s) if public(&s.vis) => {
                self.fields(&scope.item(&s.ident.to_string()), &s.fields, false);
            }
            Item::Enum(e) if public(&e.vis) => {
                let owner = scope.item(&e.ident.to_string());
                for v in &e.variants {
                    // the fields of a variant are as public as the enum
                    self.fields(&format!("{owner}::{}", v.ident), &v.fields, true);
                }
                let verdicts = e
                    .variants
                    .iter()
                    .filter(|v| VERDICTS.contains(&v.ident.to_string().as_str()))
                    .count();
                if verdicts >= 2 {
                    let seen = format!("enum {} is a hand-written verdict", e.ident);
                    self.add(owner, line(e.ident.span()), seen);
                }
            }
            _ => {}
        }
    }
}

fn look(file: &SourceFile) -> Vec<(String, usize, String)> {
    let mut seen = Seen(Vec::new());
    each_item(file, &mut |scope, item| {
        if !scope.test {
            seen.item(scope, item);
        }
    });
    seen.0
}

/// The last name of a place (`a::T::may_x->` = `may_x`, `a::S.allowed` = `allowed`).
fn last_name(item: &str) -> &str {
    let item = item.trim_end_matches("->");
    item.rsplit([':', '.', '#']).next().unwrap_or(item)
}

impl Check for DecisionShape {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A permission or policy answer is a decision, not a bare bool or an own Allow/Deny enum (by name only: blind for other names, type aliases, macros and trait impls).")
    }

    fn fix(&self) -> Fix {
        Fix("Answer with the decision standard (a ruling with its reason).")
    }

    fn inspect(&self, repo: &Repo, allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            for file in member.sources() {
                for (item, at, seen) in look(file) {
                    // excused by name, or only at this one place
                    let excused = [item.as_str(), last_name(&item)]
                        .iter()
                        .any(|n| allowed.excuse(&AllowedName((*n).to_owned())).is_some());
                    if excused {
                        continue;
                    }
                    found.push(Finding {
                        place: Place {
                            krate: member.name().clone(),
                            item: ItemPath(item),
                        },
                        spot: Spot {
                            file: file.path().clone(),
                            line: at,
                        },
                        seen: Evidence(seen),
                    });
                }
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
