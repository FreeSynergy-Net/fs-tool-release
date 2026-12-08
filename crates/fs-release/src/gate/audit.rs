//! Pattern: Collecting Parameter (the context of one run: the checks are told to look, the audit keeps what they saw and judges it).

use std::cell::RefCell;
use std::fmt;

use fs_release_chain::outcome::Stop;

use super::check::Inspection;
use super::names::CheckId;
use super::profile::{Allowed, Profile};
use super::stock::{Sorted, Stock};
use super::subject::Repo;

/// What one check left in the report.
#[derive(Clone, Debug)]
pub struct Entry {
    check: CheckId,
    outcome: Outcome,
}

/// Closed set, read in one place (printing the report).
#[derive(Clone, Debug)]
enum Outcome {
    Sorted(Sorted),
    Skipped(super::names::Reason),
}

/// The report of one repo: per crate the to-do list.
#[derive(Clone, Debug, Default)]
pub struct Report(Vec<Entry>);

impl fmt::Display for Report {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("AT-2")
    }
}

/// One run over one repo. Profile and stock are chosen by whoever starts the run.
pub struct Audit<'a> {
    repo: &'a Repo,
    profile: &'a Profile,
    stock: &'a Stock,
    report: RefCell<Report>,
}

impl<'a> Audit<'a> {
    /// A new run.
    #[must_use]
    pub fn new(repo: &'a Repo, profile: &'a Profile, stock: &'a Stock) -> Self {
        Self {
            repo,
            profile,
            stock,
            report: RefCell::default(),
        }
    }

    /// The repo to look at.
    #[must_use]
    pub fn repo(&self) -> &Repo {
        self.repo
    }

    /// What the profile excuses for this check.
    #[must_use]
    pub fn allowed(&self, _check: CheckId) -> Allowed {
        todo!("AT-2")
    }

    /// Takes what a check saw. The return is the one of `Task::run`: a note, `skipped: <why>`, or red.
    ///
    /// # Errors
    /// [`Stop::Red`] when the profile blocks on a finding that is not old stock.
    pub fn take(&self, _check: CheckId, _seen: Inspection) -> Result<String, Stop> {
        todo!("AT-2")
    }

    /// The report when the run is over.
    #[must_use]
    pub fn into_report(self) -> Report {
        self.report.into_inner()
    }
}
