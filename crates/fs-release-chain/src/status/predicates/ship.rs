//! Pattern: Specification – the predicates of the way out: land (10), tag and release (11), catalog line (12).

use crate::status::facts::{Catalog, Shipped};
use crate::status::predicates::{Ask, DoneWhen};
use crate::status::state::{Reason, StepState};

/// Step 10: the head is part of the base branch.
pub struct Landed;

impl DoneWhen for Landed {
    fn name(&self) -> &'static str {
        "landed"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        let facts = ask.facts;
        if facts.on_base {
            return StepState::Done(Reason::default());
        }
        // Only one branch of a base lands fast-forward: the one a standing row already names goes first.
        match facts.siblings.iter().find(|other| other.reviewed) {
            Some(other) => StepState::Waits(Reason::new(
                ask.words.fill("waits.rebase", &[&other.branch]),
            )),
            None => StepState::Waits(Reason::new(ask.words.fill("waits.land", &[]))),
        }
    }
}

/// Step 11: a tag on the head, and a published release with files.
pub struct TaggedReleased;

impl DoneWhen for TaggedReleased {
    fn name(&self) -> &'static str {
        "tagged-released"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        match &ask.facts.shipped {
            Shipped::Released(tag) => StepState::Done(Reason::new(tag)),
            Shipped::TagOnly(tag) => {
                StepState::Running(Reason::new(ask.words.fill("running.release", &[tag])))
            }
            Shipped::NoTag => StepState::Waits(Reason::new(ask.words.fill("waits.tag", &[]))),
        }
    }
}

/// Step 12: the catalog names the tag (the channel itself has no reader yet; the data file says so).
pub struct CatalogTag;

impl DoneWhen for CatalogTag {
    fn name(&self) -> &'static str {
        "catalog-tag"
    }

    fn judge(&self, ask: &Ask) -> StepState {
        match ask.facts.catalog {
            Catalog::Current => StepState::Done(Reason::new(ask.words.fill("note.channel", &[]))),
            Catalog::Behind => StepState::Waits(Reason::new(ask.words.fill("waits.catalog", &[]))),
            Catalog::Unread => StepState::Unread(Reason::new(ask.words.fill(ask.arg, &[]))),
        }
    }
}
