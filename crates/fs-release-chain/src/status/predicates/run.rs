//! Pattern: Specification – the steps 1-5 on the run object: a step is done when its note fact is on the run. The `extend`
//! step also needs the required `what-is-it` line. Without a run both stay as before ("no fact reader yet", card BW-3).

use crate::runs::{ExtendState, NoteState};
use crate::status::predicates::{Ask, DoneWhen};
use crate::status::state::{Reason, StepState};

/// The word key of the card shown for a branch that has no run.
const NO_RUN: &str = "card.run-object";

/// A step done when the note named by its argument is on the run.
pub struct RunNote;

impl DoneWhen for RunNote {
    fn name(&self) -> &'static str {
        "run-note"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        let Some(run) = &ask.facts.run else {
            return StepState::Unread(Reason::new(ask.words.fill(NO_RUN, &[])));
        };
        match run.note(ask.arg) {
            NoteState::Present(fact) => StepState::Done(Reason::new(fact)),
            NoteState::Absent => {
                StepState::Waits(Reason::new(ask.words.fill("waits.note", &[ask.arg])))
            }
        }
    }
}

/// The `extend` step: the note plus the required `what-is-it` line with enough users.
pub struct RunExtend;

impl DoneWhen for RunExtend {
    fn name(&self) -> &'static str {
        "run-extend"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        let Some(run) = &ask.facts.run else {
            return StepState::Unread(Reason::new(ask.words.fill(NO_RUN, &[])));
        };
        let said = |key: &str, args: &[&str]| Reason::new(ask.words.fill(key, args));
        match run.extend(ask.arg) {
            ExtendState::Waits => StepState::Waits(said("waits.note", &[ask.arg])),
            ExtendState::NoLine => StepState::Red(said("red.what-is-it", &[])),
            ExtendState::FewUsers(min) => {
                StepState::Red(said("red.few-users", &[&min.to_string()]))
            }
            ExtendState::Done(fact) => StepState::Done(Reason::new(fact)),
        }
    }
}
