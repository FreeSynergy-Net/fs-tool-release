//! Pattern: Value object table (what a skeleton version means: a new skeleton version is a new row).

/// The facts of one skeleton version.
#[derive(Debug, PartialEq, Eq)]
pub struct Skeleton {
    /// The version as `[program] skeleton` names it.
    pub id: &'static str,
}

const TABLE: &[Skeleton] = &[Skeleton { id: "0.1.0" }];

/// The skeleton of a version, or `None` when there is no such version.
#[must_use]
pub fn of(id: &str) -> Option<&'static Skeleton> {
    TABLE.iter().find(|s| s.id == id)
}
