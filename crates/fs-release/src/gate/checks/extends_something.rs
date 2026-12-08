//! Pattern: Strategy (a crate without any impl of a contract trait; sharp for none at all, blind for whether the impl is the real purpose).

use super::super::check::{Check, Inspection};
use super::super::contracts::Contracts;
use super::super::names::{CheckId, Fix, RuleText};
use super::super::profile::Allowed;
use super::super::subject::Repo;

/// AT-2: a crate without any impl of a contract trait; sharp for none at all, blind for whether the impl is the real purpose.
pub struct ExtendsSomething {
    contracts: Contracts,
}

impl ExtendsSomething {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("extends");

    /// With the list of contracts it judges against.
    #[must_use]
    pub fn new(contracts: Contracts) -> Self {
        Self { contracts }
    }
}

impl Check for ExtendsSomething {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Every crate extends something.")
    }

    fn fix(&self) -> Fix {
        Fix("Implement the trait of the standard this crate is a kind of, or build that standard first.")
    }

    fn inspect(&self, _repo: &Repo, _allowed: &Allowed) -> Inspection {
        todo!("AT-2")
    }
}
