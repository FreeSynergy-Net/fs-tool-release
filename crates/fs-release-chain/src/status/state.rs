//! Pattern: Value object – what one step of the build workflow is on the facts (done, running, waits, red, unread) and how
//! much of the workflow is done. Nothing here is stored: a state is computed from facts every time it is asked for.

use std::fmt;

/// A sentence that says why a step is in its state (already worded, in the language of the run).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reason(String);

impl Reason {
    #[must_use]
    pub fn new(text: impl Into<String>) -> Reason {
        Reason(text.into())
    }

    /// The sentence, empty when there is nothing to add.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// The state of one step, as its facts say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepState {
    /// The "done when" of the step holds; the reason may carry a note (for example "implied").
    Done(Reason),
    /// A fact is in progress (CI running).
    Running(Reason),
    /// Somebody or something has to act first; the reason names it.
    Waits(Reason),
    /// The last fact is red.
    Red(Reason),
    /// No reader of the fact exists yet; the reason names the card. Does not count in the percent.
    Unread(Reason),
}

impl StepState {
    #[must_use]
    pub fn is_done(&self) -> bool {
        matches!(self, StepState::Done(_))
    }

    /// True for a state that can be judged (everything except [`StepState::Unread`]).
    #[must_use]
    pub fn is_readable(&self) -> bool {
        !matches!(self, StepState::Unread(_))
    }

    #[must_use]
    pub fn reason(&self) -> &Reason {
        match self {
            StepState::Done(r)
            | StepState::Running(r)
            | StepState::Waits(r)
            | StepState::Red(r)
            | StepState::Unread(r) => r,
        }
    }

    /// The closed word of the state (protocol, as on the wire).
    #[must_use]
    pub fn word(&self) -> &'static str {
        match self {
            StepState::Done(_) => "done",
            StepState::Running(_) => "running",
            StepState::Waits(_) => "waits",
            StepState::Red(_) => "red",
            StepState::Unread(_) => "unread",
        }
    }

    /// The word key of the state in the words file.
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            StepState::Done(_) => "state.done",
            StepState::Running(_) => "state.running",
            StepState::Waits(_) => "state.waits",
            StepState::Red(_) => "state.red",
            StepState::Unread(_) => "state.unread",
        }
    }
}

/// How much of the workflow is done, 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Percent(u8);

impl Percent {
    /// `done` of `total` steps; no step to judge is 0 %.
    #[must_use]
    pub fn of(done: usize, total: usize) -> Percent {
        let value = (done * 100).checked_div(total).unwrap_or(0);
        Percent(u8::try_from(value.min(100)).unwrap_or(100))
    }

    /// The number, for a bar.
    #[must_use]
    pub fn value(self) -> u8 {
        self.0
    }
}

impl fmt::Display for Percent {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}%", self.0)
    }
}
