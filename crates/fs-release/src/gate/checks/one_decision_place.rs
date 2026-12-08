//! Pattern: Strategy (the same enum matched in more than one file of a crate; a heuristic, the reviewer confirms).

use super::super::check::{Check, Inspection};
use super::super::names::{CheckId, Fix, RuleText};
use super::super::profile::Allowed;
use super::super::subject::Repo;

/// AT-6: the same enum matched in more than one file of a crate; a heuristic, the reviewer confirms.
pub struct OneDecisionPlace;

impl OneDecisionPlace {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("one-decision-place");
}

impl Check for OneDecisionPlace {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A distinction is decided in one place.")
    }

    fn fix(&self) -> Fix {
        Fix("Put the variants behind one trait, or keep the single match.")
    }

    fn inspect(&self, _repo: &Repo, _allowed: &Allowed) -> Inspection {
        todo!("AT-6")
    }
}
