//! Pattern: Specification – the predicates of the two gates on a head: the CI (step 8) and the review row (step 9).

use crate::status::facts::{Ci, Review};
use crate::status::predicates::{Ask, DoneWhen};
use crate::status::state::{Reason, StepState};

/// Step 8: every required run of exactly the head is green.
pub struct CiGreen;

impl DoneWhen for CiGreen {
    fn name(&self) -> &'static str {
        "ci-green"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        match &ask.facts.ci {
            Ci::Green => StepState::Done(Reason::default()),
            Ci::Running(what) => StepState::Running(Reason::new(what)),
            Ci::Missing(what) => StepState::Waits(Reason::new(ask.words.fill("waits.ci", &[what]))),
            Ci::Red(line) => StepState::Red(Reason::new(line)),
            Ci::Unread(line) => StepState::Unread(Reason::new(line)),
        }
    }
}

/// Step 9: a standing YES row of this repo names exactly the head.
pub struct ReviewRow;

impl DoneWhen for ReviewRow {
    fn name(&self) -> &'static str {
        "review-row"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        match &ask.facts.review {
            Review::Yes => StepState::Done(Reason::default()),
            Review::Waits(what) => {
                StepState::Waits(Reason::new(ask.words.fill("waits.row", &[what])))
            }
            Review::Red(what) => StepState::Red(Reason::new(what)),
        }
    }
}
