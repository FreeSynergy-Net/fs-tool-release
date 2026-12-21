//! Pattern: Value object – the profile of the run store, read from `data/runs.toml`: where the runs live, which workflows are
//! kinds, which note words exist and what the required `what-is-it` line asks for. Nothing of it stands in code.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::runs::RunError;

/// The file, relative to the release checkout.
pub const FILE: &str = "data/runs.toml";

/// What the `what-is-it` line asks for.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct WhatIsItRules {
    pub object_kinds: Vec<String>,
    pub min_users: usize,
    pub max_users: usize,
}

/// The whole profile.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct RunRules {
    dir: PathBuf,
    workflows_dir: PathBuf,
    kind_prefix: String,
    notes: Vec<String>,
    child_kind: String,
    budget_dimensions: Vec<String>,
    task_field_names: Vec<String>,
    pub what_is_it: WhatIsItRules,
}

impl RunRules {
    /// # Errors
    /// `err.io` when the file cannot be read, `err.profile` when it is damaged.
    pub fn load(release_dir: &Path) -> Result<RunRules, RunError> {
        let path = release_dir.join(FILE);
        let text = fs::read_to_string(&path)
            .map_err(|e| RunError::new("err.io", &[&path.display().to_string(), &e.to_string()]))?;
        RunRules::parse(&text).map_err(|e| RunError::new("err.profile", &[&e]))
    }

    /// # Errors
    /// A sentence when the text is not the profile.
    pub fn parse(text: &str) -> Result<RunRules, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The store directory: `--runs-dir` when given, else the profile's.
    #[must_use]
    pub fn dir_for(&self, given: Option<&Path>) -> PathBuf {
        given.map_or_else(|| self.dir.clone(), Path::to_path_buf)
    }

    /// The directory of the workflow files of a release checkout.
    #[must_use]
    pub fn workflows_of(&self, release_dir: &Path) -> PathBuf {
        release_dir.join(&self.workflows_dir)
    }

    #[must_use]
    pub fn kind_prefix(&self) -> &str {
        &self.kind_prefix
    }

    #[must_use]
    pub fn has_note(&self, word: &str) -> bool {
        self.notes.iter().any(|n| n == word)
    }

    /// The note words in the order of the profile.
    pub fn note_words(&self) -> impl Iterator<Item = &str> {
        self.notes.iter().map(String::as_str)
    }

    /// The kind word of a child run (`build.target`).
    #[must_use]
    pub fn child_kind(&self) -> &str {
        &self.child_kind
    }

    /// The words a budget dimension may have.
    #[must_use]
    pub fn dimensions(&self) -> &[String] {
        &self.budget_dimensions
    }

    /// The Task field names the schedule parts of a record must keep.
    #[must_use]
    pub fn task_field_names(&self) -> &[String] {
        &self.task_field_names
    }

    /// The note words, for a sentence.
    #[must_use]
    pub fn listing(&self) -> String {
        self.notes.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::RunRules;

    pub(crate) const SAMPLE: &str = "dir = \"d\"\nworkflows-dir = \"w\"\nkind-prefix = \"build\"\nnotes = [\"need\", \"stock\", \"extends\", \"plan\", \"wiki\"]\nchild-kind = \"build.target\"\nbudget-dimensions = [\"money-eur\"]\ntask-field-names = [\"start\"]\n[what-is-it]\nobject-kinds = [\"object\", \"value\"]\nmin-users = 2\nmax-users = 3\n";

    #[test]
    fn reads_the_profile_and_refuses_unknown_keys() {
        let rules = RunRules::parse(SAMPLE).unwrap();
        assert!(rules.has_note("plan") && !rules.has_note("other"));
        assert!(RunRules::parse("dir = 1").is_err());
    }

    #[test]
    fn the_shipped_profile_parses() {
        let text =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/runs.toml"))
                .unwrap();
        assert!(RunRules::parse(&text).unwrap().has_note("extends"));
    }
}
