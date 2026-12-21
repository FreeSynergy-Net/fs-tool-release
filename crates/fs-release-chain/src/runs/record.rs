//! Pattern: Value object – one run: its id, kind, repo, branch, task, start and the facts of steps 1-5 that leave no other
//! trace. It stores NO step state (CUT-build-workflow.md section 2: the state is a projection).
//!
//! A CHILD run (BW-3b) adds `parent`, `target`, `round`, `depends_on`, `start`, `due`, `budget` and its `results`, all optional.
//! `depends_on`, `start`, `due` and `budget` are the INTERIM stand-in of the Task fields of the same names (CUT-task-module.md
//! sections 2a and 2b): the child record is the interim subtask. When the Task module exists the record only links to its task
//! and the edges live on the Task. The parent stores no child state (CUT-build-workflow.md section 2b).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::runs::{
    Budget, Head, Moment, RunError, RunId, RunKind, RunRules, Target, TargetResult, WhatIsIt,
};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<RunId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target: Option<Target>,
    /// The number of the child of its target under one parent (1 for the first, 2 for the first re-run, ...); 0 for a run.
    #[serde(default, skip_serializing_if = "is_zero")]
    round: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    depends_on: Vec<RunId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<Moment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    due: Option<Moment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    budget: Option<Budget>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    results: Vec<TargetResult>,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde's `skip_serializing_if` passes a reference
fn is_zero(n: &u32) -> bool {
    *n == 0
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
            parent: None,
            target: None,
            round: 0,
            depends_on: Vec::new(),
            start: None,
            due: None,
            budget: None,
            results: Vec::new(),
        }
    }

    /// A child of `parent` for `target`: same repo and branch, the kind word of the profile.
    #[must_use]
    pub fn child(
        parent: &RunRecord,
        kind: RunKind,
        id: RunId,
        target: Target,
        round: u32,
        depends_on: Vec<RunId>,
        started: i64,
    ) -> RunRecord {
        let mut child = RunRecord::new(
            id,
            kind,
            parent.repo(),
            parent.branch(),
            parent.task(),
            started,
        );
        child.parent = Some(parent.id().clone());
        child.target = Some(target);
        child.round = round;
        child.depends_on = depends_on;
        child
    }

    /// Sets `start`, `due` and `budget` (the interim Task fields).
    pub fn set_schedule(
        &mut self,
        start: Option<Moment>,
        due: Option<Moment>,
        budget: Option<Budget>,
    ) {
        self.start = start;
        self.due = due;
        self.budget = budget;
    }

    /// Records the result at `head`; a second result for the same head replaces the first.
    pub fn set_result(&mut self, result: TargetResult) {
        self.results.retain(|r| r.head() != result.head());
        self.results.push(result);
    }

    /// The result recorded at exactly `head`.
    #[must_use]
    pub fn result_at(&self, head: &Head) -> Option<&TargetResult> {
        self.results.iter().find(|r| r.head() == head)
    }

    /// Every result, one per head.
    pub fn results(&self) -> impl Iterator<Item = &TargetResult> {
        self.results.iter()
    }

    #[must_use]
    pub fn parent(&self) -> Option<&RunId> {
        self.parent.as_ref()
    }

    #[must_use]
    pub fn target(&self) -> Option<&Target> {
        self.target.as_ref()
    }

    #[must_use]
    pub fn round(&self) -> u32 {
        self.round
    }

    #[must_use]
    pub fn depends_on(&self) -> &[RunId] {
        &self.depends_on
    }

    #[must_use]
    pub fn start(&self) -> Option<Moment> {
        self.start
    }

    #[must_use]
    pub fn due(&self) -> Option<Moment> {
        self.due
    }

    #[must_use]
    pub fn budget(&self) -> Option<&Budget> {
        self.budget.as_ref()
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
