//! Pattern: Value Object (one break of one rule: where it is, and what was seen there).

use std::fmt;

use super::names::{CrateName, ItemPath, SourcePath};

/// Identity of a break: crate and item, never a line number. The stock list holds these.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub krate: CrateName,
    pub item: ItemPath,
}

/// Where to look today (for the report only, no part of the identity).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spot {
    pub file: SourcePath,
    pub line: usize,
}

/// What was seen (`parameter name: String`, `no impl of a contract trait`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence(pub String);

/// One finding. It carries no red or warn: that is the profile's decision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub place: Place,
    pub spot: Spot,
    pub seen: Evidence,
}

impl fmt::Display for Finding {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!("AT-2")
    }
}

/// The findings of one check, ordered by place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Findings(pub Vec<Finding>);
