//! Pattern: Value object (what one run of the releases found: the releases with attested assets, what was left out and why, what the org shipped,
//! and the downloaded files).

use fs_tool_index_generator::Release;

use crate::download::Downloads;

/// Something that got no row, with the floor that refused it (for the run report).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// `Owner/name`.
    pub repo: String,
    /// The tag (empty for a whole repo).
    pub tag: String,
    /// What was refused and why.
    pub what: String,
}

/// Everything one run found.
#[derive(Debug, Default)]
pub struct Collected {
    /// The releases with at least one attested asset (assets carry their log time and run).
    pub releases: Vec<Release>,
    /// What was left out.
    pub refusals: Vec<Refusal>,
    /// Every `(crate, version)` a release of an eligible tag listed as a crate asset of its tag's shape, whether it was downloaded or attested or
    /// not: what the org shipped, for the check that no version is missing below one that has a row.
    pub shipped: Vec<(String, String)>,
    /// The downloaded files (the bytes the digests were taken from).
    pub downloads: Downloads,
}

impl Collected {
    pub(crate) fn refuse(&mut self, repo: &str, tag: &str, what: &str) {
        self.refusals.push(Refusal {
            repo: repo.into(),
            tag: tag.into(),
            what: what.into(),
        });
    }
}
