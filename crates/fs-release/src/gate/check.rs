//! Pattern: Strategy (one rule per object) + Adapter by blanket impl (every [`Check`] IS a [`Task`], so there is one run loop and no second runner).

use fs_release_chain::outcome::Stop;

use super::audit::Audit;
use super::finding::Findings;
use super::names::{CheckId, Fix, Reason, RuleText};
use super::profile::Allowed;
use super::subject::Repo;
use crate::task::Task;

/// What a check needs to look. Closed set; read in one place (the run of a static gate skips `Build` and says so).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Means {
    /// Reads files only (safe on an outside pull request).
    Source,
    /// Has to build the code of the repo.
    Build,
}

/// What came out of looking. Closed set; "could not look" is never "found nothing".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    Looked(Findings),
    CouldNot(Reason),
}

/// Pattern: Strategy – one architecture rule as one object; it says what it sees and never how strict that is.
///
/// A check never reads the profile or the stock list and never picks either: it gets only what its profile excuses for it.
pub trait Check {
    /// Id in profiles, stock list and report.
    fn id(&self) -> CheckId;

    /// The rule in one sentence.
    fn rule(&self) -> RuleText;

    /// What to do instead.
    fn fix(&self) -> Fix;

    /// What it needs to look.
    fn means(&self) -> Means {
        Means::Source
    }

    /// Looks at the repo.
    fn inspect(&self, repo: &Repo, allowed: &Allowed) -> Inspection;
}

impl<K: Check> Task<Audit<'_>> for K {
    fn name(&self) -> &'static str {
        self.id().text()
    }

    /// Checks are independent: one report shows all reds.
    fn continue_on_red(&self) -> bool {
        true
    }

    /// Inspects and hands the result to the audit, which sorts it against the stock and judges it by the profile.
    fn run(&self, _audit: &Audit<'_>) -> Result<String, Stop> {
        todo!("AT-2")
    }
}
