//! Pattern: Strategy (a pub trait or crate header without a Pattern line; sharp for presence, blind for truth).

use super::super::check::{Check, Inspection};
use super::super::names::{CheckId, Fix, RuleText};
use super::super::profile::Allowed;
use super::super::subject::Repo;

/// AT-5: a pub trait or crate header without a Pattern line; sharp for presence, blind for truth.
pub struct PatternLine;

impl PatternLine {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("pattern-line");
}

impl Check for PatternLine {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Every pub trait and every crate header names its design pattern.")
    }

    fn fix(&self) -> Fix {
        Fix("Start the doc with 'Pattern: <Name> - <one sentence>'.")
    }

    fn inspect(&self, _repo: &Repo, _allowed: &Allowed) -> Inspection {
        todo!("AT-5")
    }
}
