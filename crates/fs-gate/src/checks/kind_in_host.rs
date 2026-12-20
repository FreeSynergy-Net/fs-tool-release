//! Pattern: Strategy (the object host knows no kind: a command key of a kind in its code is a kind name in host code).

use syn::visit::Visit;

use super::hand_record_handler::is_write_key;
use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;
use crate::syntax::string_literals;

/// OL-2: in the repo of the object host, no string literal is the command key of a kind's write word (red at once).
pub struct KindInHost;

impl KindInHost {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("kind-in-host");
}

impl Check for KindInHost {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("The object host names no kind: in the repo fs-kernel-object-host no string is a `<kind>.<write word>` key (the host builds keys from the sheets; blind for a kind name written another way).")
    }

    fn fix(&self) -> Fix {
        Fix("Take the kind and its words from the sheet the host serves; never write them in host code.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        if !repo.name().0.ends_with("fs-kernel-object-host") {
            return Inspection::Looked(Findings::ordered(Vec::new()));
        }
        let mut found = Vec::new();
        for member in repo.members() {
            for file in member.sources() {
                let literals = string_literals(file.tree(), |v, t| v.visit_file(t));
                for (text, at) in literals.into_iter().filter(|(t, _)| is_write_key(t)) {
                    found.push(Finding {
                        place: Place {
                            krate: member.name().clone(),
                            item: ItemPath(text.clone()),
                        },
                        spot: Spot {
                            file: file.path().clone(),
                            line: at,
                        },
                        seen: Evidence(format!("host code names the command `{text}`")),
                    });
                }
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
