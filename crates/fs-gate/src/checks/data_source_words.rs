//! Pattern: Strategy (CUT-repository section 6: a data source is called a "repository"; a crate name that calls one a "source" or a "connection" is a hit).

use crate::check::{Check, Inspection};
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{AllowedName, CheckId, Fix, ItemPath, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;

/// RP4, first slice: crate names (the repo name and the sheet, command and text keys follow).
pub struct DataSourceWords;

impl DataSourceWords {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("data-source-words");
}

/// The words of a data source that the user's decision retired (as whole name segments).
const SOURCE_WORDS: [&str; 4] = ["source", "sources", "quelle", "quellen"];
/// The connection family: a real connection (a way, a credential, a session) keeps its word.
const CONNECTION_FAMILY: [&str; 3] = [
    "fs-connection-",
    "fs-kernel-connection",
    "fs-module-connection",
];

/// Why a crate name is a hit, or `None`.
fn hit(name: &str) -> Option<&'static str> {
    let segments: Vec<&str> = name.split(['-', '_']).collect();
    if segments.iter().any(|s| SOURCE_WORDS.contains(s)) {
        return Some("calls a data source a source: it is a repository");
    }
    let family = CONNECTION_FAMILY.iter().any(|f| name.starts_with(f));
    if !family && segments.contains(&"connection") {
        return Some(
            "says connection outside the connection family: a data source is a repository",
        );
    }
    None
}

impl Check for DataSourceWords {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A data source is called a repository (CUT-repository): no crate name with the segment source, sources, quelle or quellen, and none with connection outside the connection family (fs-connection-*, fs-kernel-connection, fs-module-connection); first slice: crate names only (repo names, sheet keys, command keys and text ids follow); classes B and C are excused by exact name in the profile.")
    }

    fn fix(&self) -> Fix {
        Fix("Name the crate by its repository word (`fs-repository-<kind>`); a real connection (way, credential, session) belongs to the connection family; an internal code port is excused by name in the profile with its reason.")
    }

    fn inspect(&self, repo: &Repo, allowed: &Allowed) -> Inspection {
        let mut found = Vec::new();
        for member in repo.members() {
            let name = member.name().0.clone();
            if allowed.excuse(&AllowedName(name.clone())).is_some() {
                continue;
            }
            if let Some(why) = hit(&name) {
                let file = member.sources().first().map(|f| f.path().clone());
                let Some(file) = file else { continue };
                found.push(Finding {
                    place: Place {
                        krate: member.name().clone(),
                        item: ItemPath("crate".into()),
                    },
                    spot: Spot { file, line: 1 },
                    seen: Evidence(format!("the crate name `{name}` {why}")),
                });
            }
        }
        Inspection::Looked(Findings::ordered(found))
    }
}
