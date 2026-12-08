//! Pattern: Strategy (an implementor of a contract trait whose tests do not call the kit; a trait without a kit is listed as debt).

use super::super::check::{Check, Inspection};
use super::super::contracts::Contracts;
use super::super::names::{CheckId, Fix, RuleText};
use super::super::profile::Allowed;
use super::super::subject::Repo;

/// AT-3: an implementor of a contract trait whose tests do not call the kit; a trait without a kit is listed as debt.
pub struct KitRun {
    contracts: Contracts,
}

impl KitRun {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("kit-run");

    /// With the list of contracts it judges against.
    #[must_use]
    pub fn new(contracts: Contracts) -> Self {
        Self { contracts }
    }
}

impl Check for KitRun {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Every implementor runs the conformance kit of its trait.")
    }

    fn fix(&self) -> Fix {
        Fix("Call the kit in the tests of this crate.")
    }

    fn inspect(&self, _repo: &Repo, _allowed: &Allowed) -> Inspection {
        todo!("AT-3")
    }
}
