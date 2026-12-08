//! Pattern: Strategy (a library crate without any impl of a trait of an interface crate).

use super::implementations;
use crate::check::{Check, Inspection};
use crate::contracts::Contracts;
use crate::finding::{Evidence, Finding, Findings, Place, Spot};
use crate::names::{CheckId, Fix, ItemPath, RuleText, SourcePath};
use crate::profile::Allowed;
use crate::subject::Repo;

/// AT-2: a library crate that extends nothing. Interface crates and bin-only crates are out of scope.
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
        RuleText("Every library crate extends something (blind for impls written by macros, and for whether the impl is the real purpose; bin-only crates are out of scope).")
    }

    fn fix(&self) -> Fix {
        Fix("Implement the trait of the standard this crate is a kind of, or build that standard first.")
    }

    fn inspect(&self, repo: &Repo, _allowed: &Allowed) -> Inspection {
        let found = repo
            .members()
            .iter()
            .filter(|m| m.library().is_some() && self.contracts.interface(&m.name().0).is_none())
            .filter(|m| implementations::of(m, &self.contracts).is_empty())
            .map(|m| Finding {
                place: Place {
                    krate: m.name().clone(),
                    item: ItemPath("crate".into()),
                },
                spot: Spot {
                    file: m
                        .sources()
                        .iter()
                        .find(|f| f.module().is_empty())
                        .map_or_else(|| SourcePath("src".into()), |f| f.path().clone()),
                    line: 1,
                },
                seen: Evidence("no impl of a trait of an interface crate".into()),
            })
            .collect();
        Inspection::Looked(Findings::ordered(found))
    }
}
