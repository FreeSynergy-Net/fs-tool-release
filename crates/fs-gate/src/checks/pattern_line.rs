//! Pattern: Strategy (a pub trait, crate header or module doc without a Pattern line; sharp for presence, blind for truth).

use syn::{Item, Visibility};

use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::{Member, Repo, SourceFile};
use crate::syntax::{docs, each_item, line};

/// AT-5: the pattern rule of CLAUDE.md section 7a.
pub struct PatternLine;

impl PatternLine {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("pattern-line");
}

fn add(
    found: &mut Vec<Finding>,
    member: &Member,
    file: &SourceFile,
    at: usize,
    item: String,
    seen: &str,
) {
    found.push(Finding {
        place: Place {
            krate: member.name().clone(),
            item: ItemPath(item),
        },
        spot: Spot {
            file: file.path().clone(),
            line: at,
        },
        seen: Evidence(seen.to_owned()),
    });
}

fn named(file: &SourceFile) -> bool {
    docs(&file.tree().attrs)
        .iter()
        .any(|l| l.contains("Pattern:"))
}

/// `mod.rs` only lists modules; the crate roots are judged as the crate header.
fn header(member: &Member, file: &SourceFile, found: &mut Vec<Finding>) {
    let path = &file.path().0;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
    let in_src = path.parent().is_some_and(|p| p.ends_with("src"));
    let root = file.module().is_empty() && in_src;
    // lib.rs is the crate header; main.rs only when there is no library
    if root {
        let is_header = name.as_deref() == Some("lib.rs") || member.library().is_none();
        if is_header && !named(file) {
            add(
                found,
                member,
                file,
                1,
                "crate".into(),
                "crate header has no Pattern: line",
            );
        }
    } else if name.as_deref() != Some("mod.rs") && !file.frozen && !named(file) {
        let item = file.module().join("::");
        add(
            found,
            member,
            file,
            1,
            item,
            "module doc has no Pattern: line",
        );
    }
}

impl Check for PatternLine {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Every pub trait (first doc line), crate header and module names its design pattern (presence only, the truth of it is the reviewer's).")
    }

    fn fix(&self) -> Fix {
        Fix("Start the doc with 'Pattern: <Name> - <one sentence>'.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            for file in member.sources() {
                header(member, file, &mut found);
                each_item(file, &mut |scope, item| {
                    let Item::Trait(t) = item else { return };
                    if scope.test || !matches!(t.vis, Visibility::Public(_)) {
                        return;
                    }
                    let first = docs(&t.attrs);
                    if !first
                        .first()
                        .is_some_and(|l| l.trim_start().starts_with("Pattern:"))
                    {
                        let name = t.ident.to_string();
                        let at = line(t.ident.span());
                        let seen = "pub trait: first doc line is no Pattern: line";
                        add(&mut found, member, file, at, scope.item(&name), seen);
                    }
                });
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
