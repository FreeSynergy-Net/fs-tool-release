//! Pattern: Value object – the old-stock list of the observer (`data/observer-old-stock.toml`): branches that existed before
//! runs did. It may only get shorter (CLAUDE.md 7a.14); nothing adds to it by command.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::runs::RunError;

/// The file, relative to the release checkout.
const FILE: &str = "data/observer-old-stock.toml";

#[derive(Deserialize)]
struct Repo {
    branches: BTreeSet<String>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    old: BTreeMap<String, Repo>,
}

/// The pairs of repo name and branch that do not count as new.
#[derive(Debug, Clone, Default)]
pub struct OldStock {
    old: BTreeMap<String, BTreeSet<String>>,
}

impl OldStock {
    /// Reads the list of the release checkout; no file is an empty list.
    ///
    /// # Errors
    /// `err.profile` when the file is damaged.
    pub fn load(release_dir: &Path) -> Result<OldStock, RunError> {
        let path = release_dir.join(FILE);
        let Ok(text) = fs::read_to_string(&path) else {
            return Ok(OldStock::default());
        };
        OldStock::parse(&text).map_err(|e| RunError::new("err.profile", &[&e]))
    }

    /// # Errors
    /// A sentence when the text is not the list.
    pub fn parse(text: &str) -> Result<OldStock, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        let old = file.old.into_iter().map(|(k, v)| (k, v.branches)).collect();
        Ok(OldStock { old })
    }

    /// Is this branch of the repo (name) old stock?
    #[must_use]
    pub fn has(&self, repo: &str, branch: &str) -> bool {
        self.old.get(repo).is_some_and(|b| b.contains(branch))
    }
}

#[cfg(test)]
mod tests {
    use super::OldStock;

    #[test]
    fn only_listed_pairs_are_old() {
        let s = OldStock::parse("[old.fs-demo]\nbranches = [\"unreviewed/a\"]\n").unwrap();
        assert!(s.has("fs-demo", "unreviewed/a"));
        assert!(!s.has("fs-demo", "unreviewed/b") && !s.has("fs-other", "unreviewed/a"));
    }
}
