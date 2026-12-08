//! Pattern: Value Object (one break of one rule: where it is, and what was seen there).

use std::fmt;

use crate::names::{CrateName, ItemPath, SourcePath};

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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}  {}  [{}]",
            self.spot.file.0.display(),
            self.spot.line,
            self.seen.0,
            self.place.item.0
        )
    }
}

/// The findings of one check, ordered by place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Findings(pub Vec<Finding>);

impl Findings {
    /// Ordered by place, one finding per place (the report is deterministic).
    #[must_use]
    pub fn ordered(mut found: Vec<Finding>) -> Self {
        found.sort_by(|a, b| {
            (&a.place, &a.spot.file, a.spot.line).cmp(&(&b.place, &b.spot.file, b.spot.line))
        });
        found.dedup_by(|a, b| a.place == b.place);
        Self(found)
    }
}
