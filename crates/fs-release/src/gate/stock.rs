//! Pattern: Specification + Memento (the old stock: the breaks that existed before a check, by place; compared with the list of `origin/main` it may only get shorter).
//!
//! Same ratchet idea as `program_code::legacy`, held by place instead of by count: one break cannot be traded for another.

use super::finding::{Findings, Place};
use super::names::{CheckId, Reason, RepoId, RepoName};

/// The stock shipped with this revision of fs-release (never taken from the repo under inspection).
pub const EMBEDDED: &str = include_str!("../../../../data/gate-stock.toml");

/// The old breaks of one check in one repo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    repo: RepoName,
    id: RepoId,
    check: CheckId,
    places: Vec<Place>,
}

/// The findings of one check against the stock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sorted {
    /// Not listed: the profile judges these.
    pub new: Findings,
    /// Listed: the to-do list.
    pub old: Findings,
    /// Listed but no longer found: to be struck from the list.
    pub gone: Vec<Place>,
}

/// Why a list is looser than its base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loosening(pub String);

/// The whole list. `closed` names the checks whose stock was taken: for them no entry and no place may be added.
/// A check that is not closed yet may still receive its first entries.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stock {
    closed: Vec<CheckId>,
    entries: Vec<Entry>,
}

impl Stock {
    /// Parses the data.
    ///
    /// # Errors
    /// Not valid TOML of the shape, or an unknown check id.
    pub fn parse(_text: &str, _known: &[CheckId]) -> Result<Self, Reason> {
        todo!("AT-2")
    }

    /// Splits findings into new, old and gone.
    #[must_use]
    pub fn sort(&self, _repo: RepoId, _check: CheckId, _found: Findings) -> Sorted {
        todo!("AT-2")
    }

    /// The ratchet: every way in which `self` is looser than `base` (a place added to a closed check, a check opened again).
    #[must_use]
    pub fn loosened_since(&self, _base: &Self) -> Vec<Loosening> {
        todo!("AT-2")
    }
}
