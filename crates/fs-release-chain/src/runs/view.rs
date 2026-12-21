//! Pattern: Facade over a record – a run together with the rules of the profile; the status projection TELLS it which note it
//! wants and gets yes / no / what is missing, it never digs in the record itself.

use std::path::Path;

use crate::runs::{Children, FileRunStore, Head, RunError, RunRecord, RunRules, RunStore};

/// What a note step finds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteState {
    /// The note is there; the text is its fact.
    Present(String),
    Absent,
}

/// What the `extend` step finds: it needs the `extends` note AND the required `what-is-it` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtendState {
    /// No `extends` note yet.
    Waits,
    /// The note is there, the line is missing.
    NoLine,
    /// The line names fewer users than the profile asks for and gives no reason.
    FewUsers(usize),
    /// Both there; the text is the line.
    Done(String),
}

/// One run with its rules.
#[derive(Debug, Clone)]
pub struct RunView {
    record: RunRecord,
    rules: RunRules,
    children: Vec<RunRecord>,
}

impl RunView {
    #[must_use]
    pub fn new(record: RunRecord, rules: RunRules) -> RunView {
        RunView {
            record,
            rules,
            children: Vec::new(),
        }
    }

    /// The run of `branch` in `repo` of the store the profile (and `--runs-dir`) names; `None` when there is none.
    ///
    /// # Errors
    /// The error of the profile or the store.
    pub fn read(
        release_dir: &Path,
        runs_dir: Option<&Path>,
        repo: &str,
        branch: &str,
    ) -> Result<Option<RunView>, RunError> {
        let rules = RunRules::load(release_dir)?;
        let store = FileRunStore::new(rules.dir_for(runs_dir));
        let Some(record) = store.find(repo, branch)? else {
            return Ok(None);
        };
        let all = store.all()?;
        Ok(Some(RunView::new(record, rules).with_children(all)))
    }

    /// The same view with the child runs among `records` (the others are ignored).
    #[must_use]
    pub fn with_children(mut self, records: Vec<RunRecord>) -> RunView {
        self.children = records
            .into_iter()
            .filter(|r| r.parent() == Some(self.record.id()))
            .collect();
        self
    }

    /// True when the run has child runs.
    #[must_use]
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// (green, all) targets at exactly `head`, the newest child of each target; `None` when the run has no children.
    #[must_use]
    pub fn targets_green(&self, head: &str) -> Option<(usize, usize)> {
        let children = Children::of(self.record.id(), &self.children);
        if children.is_empty() {
            return None;
        }
        let head = Head::parse(head).ok()?;
        Some(children.green_count(&head))
    }

    #[must_use]
    pub fn record(&self) -> &RunRecord {
        &self.record
    }

    /// Is the note of `word` there?
    #[must_use]
    pub fn note(&self, word: &str) -> NoteState {
        self.record
            .note(word)
            .map_or(NoteState::Absent, |v| NoteState::Present(v.to_string()))
    }

    /// The state of the `extend` step on the note `word` and the required line.
    #[must_use]
    pub fn extend(&self, word: &str) -> ExtendState {
        let NoteState::Present(fact) = self.note(word) else {
            return ExtendState::Waits;
        };
        match self.record.what_is_it() {
            None => ExtendState::NoLine,
            Some(line) if !line.is_enough(&self.rules.what_is_it) => {
                ExtendState::FewUsers(self.rules.what_is_it.min_users)
            }
            Some(line) => ExtendState::Done(format!("{fact} ({})", line.summary())),
        }
    }
}
