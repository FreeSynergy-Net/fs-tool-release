//! Pattern: Specification (the floors of the review depth: the class of a head is the HIGHEST class of any changed file; an unknown file is never machine).

use fs_tool_allow_list::Listed;

use crate::data::Data;
use crate::glob::matches;

/// The class of a head or of one change; the order is the order of the demand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Machine,
    Normal,
    Security,
}

impl Class {
    /// The name of the class in the data file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Machine => "machine",
            Self::Normal => "normal",
            Self::Security => "security",
        }
    }
}

/// How the file changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Added,
    Modified,
    Deleted,
    Renamed,
}

/// A proof the ADAPTER computed by recomputation (never by a path): the change equals `rustfmt` of the base, or it is only reviewed pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    Rustfmt,
    Pins,
}

/// One changed file of the diff.
#[derive(Debug, Clone)]
pub struct Change {
    pub path: String,
    pub status: Status,
    pub proof: Option<Proof>,
    /// The diff of this file deletes a `#[test]`.
    pub removed_test: bool,
    /// The diff adds an `#[ignore]`.
    pub added_ignore: bool,
    /// The diff adds a `continue-on-error`.
    pub added_continue_on_error: bool,
}

impl Change {
    /// A plain modified file without a proof and without a loosened test.
    #[must_use]
    pub fn modified(path: &str) -> Self {
        Self {
            path: path.to_string(),
            status: Status::Modified,
            proof: None,
            removed_test: false,
            added_ignore: false,
            added_continue_on_error: false,
        }
    }
}

/// The class of a head, the rows it needs and why (one line per change that is above machine).
#[derive(Debug)]
pub struct Verdict {
    pub class: Class,
    pub rows: u32,
    pub reasons: Vec<String>,
}

/// Files whose change steers the release itself or the agents that hold push rights: always security (the classifier and its data included).
const SECURITY_PATHS: [&str; 8] = [
    "data/security-list.toml",
    "data/review-depth.toml",
    ".fs/release.toml",
    "CLAUDE.md",
    "AGENTS.md",
    "crates/fs-tool-review-depth/",
    ".claude/",
    "crates/fs-gate/",
];

/// Paths in the tool repo itself that are security: workflows and actions.
const TOOL_SECURITY_PREFIXES: [&str; 2] = [".github/workflows/", "actions/"];

const CODE_OR_DATA: [&str; 5] = [".rs", ".toml", ".yaml", ".yml", ".json"];

/// The class of a head from its changes. `repo` is `Owner/name` of the head's repo, `tool_repo` the slug of the tool repo.
#[must_use]
pub fn classify(
    changes: &[Change],
    data: &Data,
    security: &Listed,
    repo: &str,
    tool_repo: &str,
) -> Verdict {
    let mut class = Class::Machine;
    let mut reasons = Vec::new();
    for change in changes {
        let (one, why) = classify_one(change, data, security, repo, tool_repo);
        if one > Class::Machine {
            reasons.push(format!("{}: {why}", change.path));
        }
        class = class.max(one);
    }
    if changes.is_empty() {
        class = Class::Normal;
        reasons.push("no changed file: nothing to prove, so a person looks".to_string());
    }
    let rows = data.rows(class.name()).unwrap_or(2);
    Verdict {
        class,
        rows,
        reasons,
    }
}

fn classify_one(
    c: &Change,
    data: &Data,
    security: &Listed,
    repo: &str,
    tool_repo: &str,
) -> (Class, &'static str) {
    if let Some(why) = security_reason(c, security, repo, tool_repo) {
        return (Class::Security, why);
    }
    if c.status == Status::Renamed {
        return (Class::Normal, "a renamed file is a change of its kind");
    }
    if machine_kind(c, data) {
        (Class::Machine, "machine")
    } else {
        (
            Class::Normal,
            "not a machine kind (an unknown file is never machine)",
        )
    }
}

fn security_reason(
    c: &Change,
    security: &Listed,
    repo: &str,
    tool_repo: &str,
) -> Option<&'static str> {
    if c.removed_test || c.added_ignore || c.added_continue_on_error {
        return Some("removes or loosens a test, a kit row or a gate");
    }
    if SECURITY_PATHS
        .iter()
        .any(|p| c.path == *p || (p.ends_with('/') && c.path.starts_with(p)))
    {
        return Some("a file that steers the release, the gates, the classifier or the agents");
    }
    if repo == tool_repo && TOOL_SECURITY_PREFIXES.iter().any(|p| c.path.starts_with(p)) {
        return Some("a workflow or an action of the tool repo");
    }
    let krate = c
        .path
        .strip_prefix("crates/")
        .and_then(|rest| rest.split('/').next())
        .unwrap_or("");
    // the security list names repos without the owner
    let repo_name = repo.rsplit('/').next().unwrap_or(repo);
    if security.contains_in(krate, repo_name) {
        return Some("a crate or repo of the security list");
    }
    None
}

fn machine_kind(c: &Change, data: &Data) -> bool {
    let Some(machine) = data.classes.iter().find(|k| k.name == "machine") else {
        return false;
    };
    machine.kinds.iter().any(|name| {
        let Some(kind) = data.kinds.get(name) else {
            return false;
        };
        match kind.proof.as_deref() {
            Some("rustfmt") => c.proof == Some(Proof::Rustfmt) && c.status == Status::Modified,
            Some("pins") => c.proof == Some(Proof::Pins) && c.status == Status::Modified,
            _ => {
                // behaviour is never text: code and data files are not docs, whatever folder they sit in
                !CODE_OR_DATA.iter().any(|ext| c.path.ends_with(ext))
                    && kind.paths.iter().any(|p| matches(p, &c.path))
                    && !kind.except.iter().any(|p| matches(p, &c.path))
            }
        }
    })
}
