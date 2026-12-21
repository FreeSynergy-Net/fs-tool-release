//! Pattern: Specification – the predicates of the steps before the CI: the branch exists, and steps that leave no fact of
//! their own today.

use crate::git::short;
use crate::status::predicates::{Ask, DoneWhen};
use crate::status::state::{Reason, StepState};

/// Steps 1–5 (need, have, extend, think, wiki) leave no fact yet; a head on the branch implies they happened.
pub struct ImpliedByBranch;

impl DoneWhen for ImpliedByBranch {
    fn name(&self) -> &'static str {
        "implied-by-branch"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        match &ask.facts.head {
            Some(_) => StepState::Done(Reason::new(ask.words.fill("note.implied", &[]))),
            None => StepState::Waits(Reason::new(ask.words.fill("waits.branch", &[]))),
        }
    }
}

/// Step 6: the branch has a head on the remote.
pub struct BranchHead;

impl DoneWhen for BranchHead {
    fn name(&self) -> &'static str {
        "branch-head"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        match &ask.facts.head {
            Some(head) => StepState::Done(Reason::new(short(head))),
            None => StepState::Waits(Reason::new(ask.words.fill("waits.branch", &[]))),
        }
    }
}

/// A step whose fact has no reader yet; the argument is the word key of the card that will add it.
pub struct NoFactSource;

impl DoneWhen for NoFactSource {
    fn name(&self) -> &'static str {
        "no-fact-source"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        StepState::Unread(Reason::new(ask.words.fill(ask.arg, &[])))
    }
}
