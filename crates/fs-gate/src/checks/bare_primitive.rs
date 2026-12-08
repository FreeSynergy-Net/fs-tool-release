//! Pattern: Strategy (a bare String, str, bool or number in a public signature of an interface or kit crate).
//!
//! The rule ("not every operator is bad"), in full in `judgement.rs`:
//! NEVER flagged: a fact an object states about itself (`is_empty`, `contains`, `==`, `<`), comparisons, arithmetic, and
//! values without a meaning of their own (length, index: the allow list of the profile).
//! FLAGGED: bare values with a meaning. A permission answered with bool is left to `decision-shape`.
//! UNSURE: report only, an allow entry with one line of reason, an Opus reviewer decides.

use syn::spanned::Spanned;
use syn::{
    GenericArgument, ImplItem, Item, PathArguments, TraitItem, Type, TypeParamBound, Visibility,
};

use super::implementations::type_name;
use super::judgement::{answers_bool, is_fact, is_policy};
use super::reachable::Reachable;
use crate::check::{Check, Inspection};
use crate::contracts::Contracts;
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{AllowedName, CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::{Repo, SourceFile};
use crate::syntax::{each_item, is_test, line};

/// AT-4: bare values with a meaning in public signatures.
pub struct NoBarePrimitive {
    contracts: Contracts,
}

impl NoBarePrimitive {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("bare-primitive");

    /// With the list of contracts it judges against.
    #[must_use]
    pub fn new(contracts: Contracts) -> Self {
        Self { contracts }
    }
}

const BARE: [&str; 18] = [
    "String", "str", "bool", "char", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16",
    "i32", "i64", "i128", "isize", "f32", "f64",
];

/// Wrappers whose content is still the value the caller handles.
const WRAPPERS: [&str; 7] = ["Option", "Vec", "Result", "Box", "Cow", "Into", "AsRef"];

fn arguments(args: &PathArguments) -> bool {
    let PathArguments::AngleBracketed(a) = args else {
        return false;
    };
    // the first type only: the error of a `Result` is not the value
    a.args
        .iter()
        .find_map(|g| match g {
            GenericArgument::Type(t) => Some(bare(t)),
            _ => None,
        })
        .unwrap_or(false)
}

fn bare(ty: &Type) -> bool {
    match ty {
        Type::Path(p) => p.path.segments.last().is_some_and(|s| {
            let name = s.ident.to_string();
            (s.arguments.is_empty() && BARE.contains(&name.as_str()))
                || (WRAPPERS.contains(&name.as_str()) && arguments(&s.arguments))
        }),
        Type::Reference(r) => bare(&r.elem),
        Type::Slice(s) => bare(&s.elem),
        Type::Array(a) => bare(&a.elem),
        Type::Paren(p) => bare(&p.elem),
        Type::Tuple(t) => t.elems.iter().any(bare),
        Type::ImplTrait(i) => i.bounds.iter().any(|b| match b {
            TypeParamBound::Trait(t) => t.path.segments.last().is_some_and(|s| {
                WRAPPERS.contains(&s.ident.to_string().as_str()) && arguments(&s.arguments)
            }),
            _ => false,
        }),
        _ => false,
    }
}

struct Signatures<'a> {
    krate: &'a crate::names::CrateName,
    file: &'a SourceFile,
    allowed: &'a Allowed,
    found: Vec<Finding>,
}

impl Signatures<'_> {
    fn add(&mut self, item: String, at: usize, seen: String) {
        self.found.push(Finding {
            place: Place {
                krate: self.krate.clone(),
                item: ItemPath(item),
            },
            spot: Spot {
                file: self.file.path().clone(),
                line: at,
            },
            seen: Evidence(seen),
        });
    }

    fn excused(&self, name: &str) -> bool {
        self.allowed.excuse(&AllowedName(name.to_owned())).is_some()
    }

    fn signature(&mut self, owner: &str, sig: &syn::Signature) {
        let name = sig.ident.to_string();
        // a permission answered with bool belongs to `decision-shape`, not here a second time
        let policy = is_policy(&name) && answers_bool(sig);
        if is_fact(sig) || policy || self.excused(&name) {
            return;
        }
        let at = line(sig.ident.span());
        for (n, input) in sig.inputs.iter().enumerate() {
            let syn::FnArg::Typed(arg) = input else {
                continue;
            };
            let param = match &*arg.pat {
                syn::Pat::Ident(i) => i.ident.to_string(),
                _ => n.to_string(),
            };
            if bare(&arg.ty) && !self.excused(&param) {
                let item = format!("{owner}{name}#{param}");
                let seen = format!("fn {name}: parameter {param} is bare");
                self.add(item, line(arg.ty.span()), seen);
            }
        }
        if let syn::ReturnType::Type(_, ty) = &sig.output {
            if bare(ty) {
                self.add(
                    format!("{owner}{name}->"),
                    at,
                    format!("fn {name}: returns a bare value"),
                );
            }
        }
    }
}

impl Check for NoBarePrimitive {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Public signatures of interface and kit crates take and return objects, not primitives (blind for type aliases, bounds in generics, struct fields and bodies).")
    }

    fn fix(&self) -> Fix {
        Fix("Give the value a type that checks it once.")
    }

    fn inspect(&self, repo: &Repo, allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        let scoped = repo.members().iter().filter(|m| {
            self.contracts.interface(&m.name().0).is_some()
                || self.contracts.kit_crate(m.name()).is_some()
        });
        for member in scoped {
            let reachable = Reachable::of(member);
            for file in member.sources() {
                let mut seen = Signatures {
                    krate: member.name(),
                    file,
                    allowed,
                    found: Vec::new(),
                };
                each_item(file, &mut |scope, item| {
                    if scope.test || !reachable.is(&scope.module) {
                        return;
                    }
                    let public = |v: &Visibility| matches!(v, Visibility::Public(_));
                    match item {
                        Item::Fn(f) if public(&f.vis) => {
                            seen.signature(&scope.item(""), &f.sig);
                        }
                        Item::Trait(t) if public(&t.vis) => {
                            let owner = format!("{}::", scope.item(&t.ident.to_string()));
                            for i in &t.items {
                                if let TraitItem::Fn(f) = i {
                                    seen.signature(&owner, &f.sig);
                                }
                            }
                        }
                        Item::Impl(b) if b.trait_.is_none() => {
                            let owner = format!("{}::", scope.item(&type_name(&b.self_ty)));
                            for i in &b.items {
                                if let ImplItem::Fn(f) = i {
                                    if public(&f.vis) && !is_test(&f.attrs) {
                                        seen.signature(&owner, &f.sig);
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                });
                found.append(&mut seen.found);
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
