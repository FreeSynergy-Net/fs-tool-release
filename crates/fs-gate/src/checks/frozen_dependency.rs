//! Pattern: Strategy (the id of the gate `frozen-dependency`, whose old stock lives in `data/gate-stock.toml`; the check itself runs in `fs-release-chain check-frozen-dependency`).
//!
//! The stock reader of this crate resolves every check id of the list against the registry (a closed set), so the id has to be known here. The rule is
//! judged by `fs-release-chain` (it reads the frozen-repo list and the crate owners, which this crate does not); this object only names the id and, if a
//! profile ever listed it, says that it could not look: "not run is never green".

use crate::check::{Check, Inspection};
use crate::names::{CheckId, Fix, Reason, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;

/// The gate `frozen-dependency` as a name in the stock list.
pub struct FrozenDependency;

impl FrozenDependency {
    /// The id in data.
    pub const ID: CheckId = CheckId::new("frozen-dependency");
}

impl Check for FrozenDependency {
    fn id(&self) -> CheckId {
        Self::ID
    }

    fn rule(&self) -> RuleText {
        RuleText("A checkout may not depend on a frozen repo (data/frozen-repos.toml); the dependencies that existed before the gate are the old stock, which may only shrink.")
    }

    fn fix(&self) -> Fix {
        Fix("Move the dependency to the crate that replaced the frozen one, then strike its place from the stock by the card in the repo's CHECKLIST.md.")
    }

    fn inspect(&self, _repo: &Repo, _allowed: &Allowed) -> Inspection {
        Inspection::CouldNot(Reason(
            "judged by `fs-release-chain check-frozen-dependency`, not by the architecture gate"
                .to_owned(),
        ))
    }
}
