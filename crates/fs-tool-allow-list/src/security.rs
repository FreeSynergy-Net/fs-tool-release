//! Pattern: Specification (the ONE security list `data/security-list.toml`: which crates wait for the human approval; read by the library release plan and by the
//! registry index generator, so there is exactly one reader of the file).

use std::path::Path;

/// The security list of the org (`data/security-list.toml`, section `approval`): prefixes, crate names and repos. Fails closed: a list that is unreadable,
/// not TOML or without any approval rule lists EVERY crate (every library release then is held to the security rules (listed rows, CI, signing)).
#[derive(Debug)]
pub struct Listed {
    prefixes: Vec<String>,
    names: Vec<String>,
    repos: Vec<String>,
    /// The fail-closed state: every crate is listed.
    all: bool,
    /// Why the list is fail-closed (for the log); `None` for a good list.
    reason: Option<String>,
    /// The repo the release runs in (name without owner, from `github.repository`, never an input); a repo rule lists every crate of it, whatever its name.
    repo: String,
}

impl Listed {
    /// Reads the list file; an unreadable file is the fail-closed list.
    #[must_use]
    pub fn load(path: &Path, repo: &str) -> Self {
        match std::fs::read_to_string(path) {
            Ok(t) => Self::parse(&t, repo),
            Err(e) => Self::closed(repo, format!("security list unreadable: {e}")),
        }
    }

    /// Parses the list text; broken TOML or no approval rule at all is the fail-closed list.
    #[must_use]
    pub fn parse(text: &str, repo: &str) -> Self {
        let t: toml::Table = match text.parse() {
            Ok(t) => t,
            Err(e) => return Self::closed(repo, format!("security list is not TOML: {e}")),
        };
        let names_of = |k: &str| -> Vec<String> {
            t.get("approval")
                .and_then(|a| a.get(k))
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|r| r.get("name").and_then(toml::Value::as_str))
                .map(str::to_owned)
                .collect()
        };
        let (prefixes, names, repos) = (names_of("prefix"), names_of("crate"), names_of("repo"));
        if prefixes.is_empty() && names.is_empty() && repos.is_empty() {
            return Self::closed(repo, "security list has no approval rule".into());
        }
        Self {
            prefixes,
            names,
            repos,
            all: false,
            reason: None,
            repo: repo.to_owned(),
        }
    }

    fn closed(repo: &str, reason: String) -> Self {
        Self {
            prefixes: vec![],
            names: vec![],
            repos: vec![],
            all: true,
            reason: Some(reason),
            repo: repo.to_owned(),
        }
    }

    /// A list that lists nothing (only to find which crates are publishable).
    #[must_use]
    pub fn none() -> Self {
        Self {
            prefixes: vec![],
            names: vec![],
            repos: vec![],
            all: false,
            reason: None,
            repo: String::new(),
        }
    }

    /// Why the list lists everything, if it does.
    #[must_use]
    pub fn closed_reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    /// True when the crate waits for the approval: listed prefix, listed crate, listed repo, or the fail-closed list.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.contains_in(name, &self.repo)
    }

    /// As [`Self::contains`] for a crate released from `repo` (the repo name without the owner): a listed REPO lists every crate of it, whatever its name.
    #[must_use]
    pub fn contains_in(&self, name: &str, repo: &str) -> bool {
        self.all
            || self.names.iter().any(|n| n == name)
            || self.prefixes.iter().any(|p| name.starts_with(p))
            || self.repos.iter().any(|r| r == repo)
    }
}
