//! Pattern: Strategy (stop rule 1 of the design review: no new pointer crate, re-export or deprecated adapter; a crate that only re-exports another is a shim).

use syn::{Item, Visibility};

use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;

/// A library crate whose root holds only `pub use` lines (and docs, attributes, plain `use`) is a pointer: it carries no code of its own.
pub struct PointerCrate;

impl PointerCrate {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("pointer-crate");
}

/// Whether the items are a pointer: at least one `pub use`, and nothing else but plain `use` and `extern crate`.
fn only_pointers(items: &[Item]) -> bool {
    let mut any = false;
    for item in items {
        match item {
            Item::Use(u) if matches!(u.vis, Visibility::Public(_)) => any = true,
            Item::Use(_) | Item::ExternCrate(_) => {}
            _ => return false,
        }
    }
    any
}

impl Check for PointerCrate {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("No pointer crate: a library whose root only re-exports (`pub use`) another crate carries nothing of its own; no shims, the final name is born at once (CLAUDE.md section 7a.13; looks at the crate root only, blind for a pointer hidden in a module file).")
    }

    fn fix(&self) -> Fix {
        Fix("Name the crate by its final name and let callers use it; where a rename is needed, move the code and fix every reference in the same go, leaving no pointer behind.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            if member.library().is_none() {
                continue;
            }
            for file in member.sources() {
                let in_src = file.path().0.parent().is_some_and(|p| p.ends_with("src"));
                let is_lib = file.path().0.file_name().is_some_and(|n| n == "lib.rs");
                if file.module().is_empty() && in_src && is_lib && only_pointers(&file.tree().items)
                {
                    found.push(Finding {
                        place: Place {
                            krate: member.name().clone(),
                            item: ItemPath("crate".into()),
                        },
                        spot: Spot {
                            file: file.path().clone(),
                            line: 1,
                        },
                        seen: Evidence("the crate root only re-exports: a pointer crate".into()),
                    });
                }
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
