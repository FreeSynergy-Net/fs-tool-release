//! Pattern: Value object – one run: its id, kind, repo, branch, task, start and the facts of steps 1-5 that leave no other
//! trace. It stores NO step state (CUT-build-workflow.md section 2: the state is a projection).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::runs::{RunError, RunId, RunKind, RunRules, WhatIsIt};

/// The record of one run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    id: RunId,
    kind: RunKind,
    repo: String,
    branch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    task: Option<String>,
    started: i64,
    #[serde(default)]
    notes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    what_is_it: Option<WhatIsIt>,
}

impl RunRecord {
    #[must_use]
    pub fn new(
        id: RunId,
        kind: RunKind,
        repo: &str,
        branch: &str,
        task: Option<&str>,
        started: i64,
    ) -> RunRecord {
        RunRecord {
            id,
            kind,
            repo: repo.to_string(),
            branch: branch.to_string(),
            task: task.map(str::to_string),
            started,
            notes: BTreeMap::new(),
            what_is_it: None,
        }
    }

    /// Sets the fact of a note word.
    ///
    /// # Errors
    /// `err.note-word` when the profile has no such word, `err.note-empty` when the value is blank.
    pub fn set_note(&mut self, word: &str, value: &str, rules: &RunRules) -> Result<(), RunError> {
        if !rules.has_note(word) {
            return Err(RunError::new("err.note-word", &[word, &rules.listing()]));
        }
        let value = value.trim();
        if value.is_empty() {
            return Err(RunError::new("err.note-empty", &[word]));
        }
        self.notes.insert(word.to_string(), value.to_string());
        Ok(())
    }

    pub fn set_what_is_it(&mut self, line: WhatIsIt) {
        self.what_is_it = Some(line);
    }

    #[must_use]
    pub fn note(&self, word: &str) -> Option<&str> {
        self.notes.get(word).map(String::as_str)
    }

    #[must_use]
    pub fn what_is_it(&self) -> Option<&WhatIsIt> {
        self.what_is_it.as_ref()
    }

    #[must_use]
    pub fn id(&self) -> &RunId {
        &self.id
    }

    #[must_use]
    pub fn kind(&self) -> &RunKind {
        &self.kind
    }

    #[must_use]
    pub fn repo(&self) -> &str {
        &self.repo
    }

    #[must_use]
    pub fn branch(&self) -> &str {
        &self.branch
    }

    #[must_use]
    pub fn task(&self) -> Option<&str> {
        self.task.as_deref()
    }

    #[must_use]
    pub fn started(&self) -> i64 {
        self.started
    }

    /// True when this run is for `branch` of `repo` (a slug or a name; case does not count).
    #[must_use]
    pub fn is_for(&self, repo: &str, branch: &str) -> bool {
        self.branch == branch && self.repo.eq_ignore_ascii_case(repo)
    }
}
