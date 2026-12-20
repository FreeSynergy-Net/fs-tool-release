//! Pattern: Strategy (a hand-written record write handler: the shared words of the object layer exist, so a new one is the old way).

use syn::{visit::Visit, Item};

use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;
use crate::syntax::{each_item, string_literals};

/// The write words of the function sets (`records`, `records.trash`): fixed by the standard, append-only.
pub(super) const WRITE_WORDS: [&str; 5] = ["create", "update", "delete", "restore", "purge"];

/// OL-1: a `Handler` impl whose key is `<kind>.create` / `.update` / `.delete` / `.restore` / `.purge` is hand-written CRUD.
pub struct HandRecordHandler;

impl HandRecordHandler {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("hand-record-handler");
}

/// Whether `text` is a command key of a write word (`recipe.create`, `person.profile.delete`).
pub(super) fn is_write_key(text: &str) -> bool {
    text.rsplit_once('.')
        .is_some_and(|(kind, word)| !kind.is_empty() && WRITE_WORDS.contains(&word))
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || matches!(b, b'.' | b'-' | b'_'))
}

impl Check for HandRecordHandler {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("No hand-written handler of a record write word (create, update, delete, restore, purge): the shared words of fs-record-words serve every kind (looks at `impl Handler<..>` whose `key` names such a command; blind for keys built at run time).")
    }

    fn fix(&self) -> Fix {
        Fix("Declare the kind as a sheet that joins the set `records` (+ `records.trash`) and let the object host serve the word.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            for file in member.sources() {
                each_item(file, &mut |scope, item| {
                    let Item::Impl(imp) = item else { return };
                    let is_handler = imp.trait_.as_ref().is_some_and(|(path, _)| {
                        path.segments.last().is_some_and(|s| s.ident == "Handler")
                    });
                    if scope.test || !is_handler {
                        return;
                    }
                    for member_item in &imp.items {
                        let syn::ImplItem::Fn(f) = member_item else {
                            continue;
                        };
                        if f.sig.ident != "key" {
                            continue;
                        }
                        let literals = string_literals(&f.block, |v, b| v.visit_block(b));
                        for (text, at) in literals.into_iter().filter(|(t, _)| is_write_key(t)) {
                            found.push(Finding {
                                place: Place {
                                    krate: member.name().clone(),
                                    item: ItemPath(scope.item(&text)),
                                },
                                spot: Spot {
                                    file: file.path().clone(),
                                    line: at,
                                },
                                seen: Evidence(format!("a handler of `{text}` written by hand")),
                            });
                        }
                    }
                });
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
