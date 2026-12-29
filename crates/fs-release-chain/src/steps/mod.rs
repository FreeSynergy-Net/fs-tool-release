//! Pattern: Strategy (one type per command behind the `Step` trait; the registry hands them out in chain order).

use crate::ctx::Ctx;
use crate::ledger::Ledger;
use crate::meta::Meta;
use fs_tool_sys::outcome::StepResult;

mod all_green;
mod catalog;
mod changelog_link;
mod ci;
mod crate_served;
mod first_landing;
mod first_tag;
mod frozen_guard;
mod full_run;
mod head_ff;
mod identity;
mod index_dryrun;
mod index_run;
mod local;
mod owner_guard;
mod package_probe;
mod proof;
mod publish;
mod release_read;
mod version;

pub use all_green::{AllGreen, AllGreenMain};
pub use catalog::{Bump, Check, Sign, PROJECT_KEY_FPR};
pub use ci::{Release, WaitCi};
pub use crate_served::CrateServed;
pub use first_landing::FirstLanding;
pub use first_tag::FirstTag;
pub use frozen_guard::{require as require_not_frozen, FrozenRepo};
pub use full_run::FullRun;
pub use head_ff::HeadFf;
pub use identity::Identity;
pub use index_dryrun::IndexDryrun;
pub use index_run::IndexRun;
pub use local::{Approval, Gates, Report};
pub use owner_guard::require_current_org;
pub use package_probe::PackageProbe;
pub use proof::LsRemoteProof;
pub use publish::{MergeFf, Push, Tag};
pub use release_read::ReleaseRead;
pub use version::Version;

/// What a command sees: the run context, the log, and the commit the branch head is at right now.
pub struct Frame<'a> {
    pub ctx: &'a Ctx<'a>,
    pub ledger: &'a Ledger,
    pub head: &'a str,
}

/// One command of the chain. Every command is idempotent: it first checks whether its result already exists and then
/// reports it as done without doing it a second time.
pub trait Step {
    /// Fixed facts: name, risk, reach, preview sentence, undo.
    fn meta(&self) -> Meta;

    /// Does the work or finds it done.
    ///
    /// # Errors
    /// A [`Stop`](fs_tool_sys::outcome::Stop): halt (somebody else has to act) or red (a check failed).
    fn run(&self, f: &Frame) -> StepResult;
}
