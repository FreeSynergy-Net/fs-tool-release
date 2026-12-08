//! Pattern: Strategy (a bare String, str, bool or integer in a public signature of an interface or kit crate; blind inside bodies and for type aliases of other crates).

use super::super::check::{Check, Inspection};
use super::super::contracts::Contracts;
use super::super::names::{CheckId, Fix, RuleText};
use super::super::profile::Allowed;
use super::super::subject::Repo;

/// AT-4: a bare String, str, bool or integer in a public signature of an interface or kit crate; blind inside bodies and for type aliases of other crates.
pub struct NoBarePrimitive {
    contracts: Contracts,
}

impl NoBarePrimitive {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("bare-primitive");

    /// With the list of contracts it judges against.
    #[must_use]
    pub fn new(contracts: Contracts) -> Self {
        Self { contracts }
    }
}

impl Check for NoBarePrimitive {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("Public signatures take and return objects, not primitives.")
    }

    fn fix(&self) -> Fix {
        Fix("Give the value a type that checks it once.")
    }

    fn inspect(&self, _repo: &Repo, _allowed: &Allowed) -> Inspection {
        todo!("AT-4")
    }
}
