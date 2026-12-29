//! The decision: which cfgs run for this repo and ref, and the flags they put on the command line.

use super::data::Entry;

/// What the gate does for one repo and ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Nothing runs; the reason is printed after `gates-skipped:`.
    Skip(String),
    /// The command runs once per cfg.
    Run(Vec<String>),
}

/// The plan for `repo` (`OWNER/NAME`) on `git_ref` (`refs/tags/...` is a release leg: the cfg is never on there).
#[must_use]
pub fn plan(entries: &[Entry], repo: &str, git_ref: &str) -> Plan {
    let cfgs: Vec<String> = entries
        .iter()
        .filter(|e| e.repos.iter().any(|r| r == repo))
        .map(|e| e.name.clone())
        .collect();
    if cfgs.is_empty() {
        return Plan::Skip(format!("repo {repo} is not listed in data/test-cfg.toml"));
    }
    if git_ref.starts_with("refs/tags/") {
        return Plan::Skip("tag run: the cfg is never on in a release leg".to_string());
    }
    Plan::Run(cfgs)
}

/// The `RUSTFLAGS` of one leg: what the caller already carries stays, the cfg is appended after it.
#[must_use]
pub fn flags(existing: Option<&str>, cfg: &str) -> String {
    match existing.map(str::trim).filter(|e| !e.is_empty()) {
        Some(e) => format!("{e} --cfg {cfg}"),
        None => format!("--cfg {cfg}"),
    }
}
