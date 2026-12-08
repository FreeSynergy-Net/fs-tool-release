//! Pattern: Specification as data (a profile lists which checks block, which only note, and what each excuses; a new stage is a new profile).

use std::collections::{BTreeMap, BTreeSet};

use super::audit::Audit;
use super::finding::Findings;
use super::names::{AllowedName, CheckId, ProfileName, Reason};
use crate::task::Task;

/// The profiles shipped with this revision of fs-release (never taken from the repo under inspection).
pub const EMBEDDED: &str = include_str!("../../../../data/gate-profiles.toml");

/// What one profile excuses for one check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allowed(BTreeSet<AllowedName>);

impl Allowed {
    /// `Some` with the excusing entry when the profile excuses this name.
    #[must_use]
    pub fn excuse(&self, _name: &str) -> Option<&AllowedName> {
        todo!("AT-4")
    }
}

/// What a profile says about the new findings of one check. Closed set; read in one place (the run of the check).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    Noted(Findings),
    Red(Findings),
}

/// One stored profile. A check that is in neither list is off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    name: ProfileName,
    block: BTreeSet<CheckId>,
    warn: BTreeSet<CheckId>,
    allow: BTreeMap<CheckId, Allowed>,
}

impl Profile {
    /// Name for the report.
    #[must_use]
    pub fn name(&self) -> &ProfileName {
        &self.name
    }

    /// Keeps of these tasks the ones the profile lists.
    #[must_use]
    pub fn select<'a>(
        &self,
        _tasks: Vec<Box<dyn Task<Audit<'a>>>>,
    ) -> Vec<Box<dyn Task<Audit<'a>>>> {
        todo!("AT-2")
    }

    /// What this check excuses here.
    #[must_use]
    pub fn allowed(&self, _check: CheckId) -> Allowed {
        todo!("AT-2")
    }

    /// Judges the findings that are not old stock.
    #[must_use]
    pub fn judge(&self, _check: CheckId, _new: Findings) -> Verdict {
        todo!("AT-2")
    }
}

/// All stored profiles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profiles(Vec<Profile>);

impl Profiles {
    /// Parses the data; a check id that no registered check has is an error (a typo must not switch a check off).
    ///
    /// # Errors
    /// Not valid TOML of the shape, an unknown check id, a check in both lists, a profile name twice.
    pub fn parse(_text: &str, _known: &[CheckId]) -> Result<Self, Reason> {
        todo!("AT-2")
    }

    /// The profile of this name.
    ///
    /// # Errors
    /// No such profile (never a silent default).
    pub fn named(&self, _name: &ProfileName) -> Result<&Profile, Reason> {
        todo!("AT-2")
    }
}
