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
    /// For a renamed file: the path it had before; the head is security when the old path is.
    pub old_path: Option<String>,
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
            old_path: None,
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
const SECURITY_FILES: [&str; 3] = [
    "data/security-list.toml",
    "data/review-depth.toml",
    ".fs/release.toml",
];

/// Folders whose change is security in the tool repo or in any repo, at ANY depth (a part of the path): the steering files of the agents, and `.github`
/// (a caller workflow carries `secrets: inherit` and `id-token` into the release chain).
const SECURITY_PARTS: [&str; 3] = [".claude", ".github", ".cargo"];

/// Files that steer agents with push rights, at any depth.
const SECURITY_NAMES: [&str; 4] = ["CLAUDE.md", "AGENTS.md", "build.rs", "deny.toml"];

/// Prefixes of the tool repo itself (and of the classifier): gates, the classifier, actions.
const SECURITY_PREFIXES: [&str; 3] = [
    "crates/fs-tool-review-depth/",
    "crates/fs-gate/",
    "actions/",
];

/// Text files of the tool repo that agents with push rights read as their orders (workflows name them): text, but security.
const AGENT_INPUT: [&str; 1] = ["docs/prompt-template.md"];

/// A docs or checklist kind covers TEXT only: an allow-list of extensions (behaviour is never text, and a script, a picture or a binary under `docs/`
/// is not documentation).
const TEXT_EXTENSIONS: [&str; 2] = [".md", ".txt"];

/// GitHub names are not case-sensitive.
fn same_repo(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Whether `repo` is one of the tool repos.
fn is_tool_repo(repo: &str, tool_repos: &[&str]) -> bool {
    tool_repos.iter().any(|t| same_repo(repo, t))
}

/// The class of a head from its changes. `repo` is `Owner/name` of the head's repo, `tool_repos` the slugs of the tool repos (`fs-tool-release` and, from the split, `fs-tool-ci`: a head in any of them is judged by the tool-repo floors).
#[must_use]
pub fn classify(
    changes: &[Change],
    data: &Data,
    security: &Listed,
    repo: &str,
    tool_repos: &[&str],
) -> Verdict {
    let mut class = Class::Machine;
    let mut reasons = Vec::new();
    for change in changes {
        let (one, why) = classify_one(change, data, security, repo, tool_repos);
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
    tool_repos: &[&str],
) -> (Class, &'static str) {
    if let Some(why) = security_reason(c, security, repo, tool_repos) {
        return (Class::Security, why);
    }
    if c.status == Status::Renamed {
        return if is_tool_repo(repo, tool_repos) {
            (Class::Security, "a renamed file of the tool repo")
        } else {
            (Class::Normal, "a renamed file is a change of its kind")
        };
    }
    if machine_kind(c, data) {
        (Class::Machine, "machine")
    } else if is_tool_repo(repo, tool_repos) {
        // the land, tag and row-reader logic, the gates, the scripts, the data and the workflows all live in the tool repo: no path of it outside
        // a machine kind is only normal
        (
            Class::Security,
            "a change of the tool repo that is not text, a checklist or a proven pin or format",
        )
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
    tool_repos: &[&str],
) -> Option<&'static str> {
    if let Some(old) = &c.old_path {
        // a rename away from a security path is checked on the OLD path too
        let before = Change {
            path: old.clone(),
            old_path: None,
            status: Status::Modified,
            proof: None,
            ..c.clone()
        };
        if let Some(why) = security_reason(&before, security, repo, tool_repos) {
            return Some(why);
        }
    }
    if c.removed_test || c.added_ignore || c.added_continue_on_error {
        return Some("removes or loosens a test, a kit row or a gate");
    }
    let name = c.path.rsplit('/').next().unwrap_or(&c.path);
    if SECURITY_FILES.contains(&c.path.as_str())
        || SECURITY_NAMES.contains(&name)
        || name.starts_with("rust-toolchain")
        || (c.path.split('/').any(|part| SECURITY_PARTS.contains(&part)) && !pins_exempt(c))
        || (is_tool_repo(repo, tool_repos)
            && (SECURITY_PREFIXES.iter().any(|p| c.path.starts_with(p))
                || AGENT_INPUT.contains(&c.path.as_str())))
    {
        return Some(
            "a file that steers the release, the gates, the classifier, a workflow or the agents",
        );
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

/// The reviewed-pins proof the adapter computed on a modified file: the only way a `.github` file is not security. It never frees `.claude` or
/// `.cargo`: a `.cargo/config.toml` is not a pin.
fn pins_exempt(c: &Change) -> bool {
    c.proof == Some(Proof::Pins)
        && c.status == Status::Modified
        && c.path.starts_with(".github/")
        && !c
            .path
            .split('/')
            .any(|part| part == ".claude" || part == ".cargo")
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
                TEXT_EXTENSIONS.iter().any(|ext| c.path.ends_with(ext))
                    && kind.paths.iter().any(|p| matches(p, &c.path))
                    && !kind.except.iter().any(|p| matches(p, &c.path))
            }
        }
    })
}
