//! Pattern: Value object – one thing that belongs to no run, as a word key plus its arguments.

use crate::status::words::Words;

/// A finding of the observer (a warning, never a red).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// An `unreviewed/*` branch on the remote without a run.
    Branch(String),
    /// A verdict row whose head is the head of no run's branch: the short head and the subject of the row.
    Row(String, String),
}

impl Finding {
    /// The sentence in the language of `words`.
    #[must_use]
    pub fn say(&self, words: &Words) -> String {
        match self {
            Finding::Branch(name) => words.fill("observer.branch", &[name]),
            Finding::Row(head, subject) => words.fill("observer.row", &[head, subject]),
        }
    }
}
