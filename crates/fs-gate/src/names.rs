//! Pattern: Value Object (the words of the gate as types; text is turned into them once, at the edge, with the check inside).

use std::path::PathBuf;

/// Id of one check, as profiles and the stock list name it. Only a check object creates one; data is resolved against these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CheckId(&'static str);

impl CheckId {
    /// The id of a check object.
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }

    /// The text, for the edge (`Task::name`, report).
    #[must_use]
    pub const fn text(self) -> &'static str {
        self.0
    }
}

/// The rule a check carries, in one sentence for the person who broke it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleText(pub &'static str);

/// What to do instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fix(pub &'static str);

/// Why a check could not look (never green).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason(pub String);

/// GitHub `repository_id`: the key of a repo, stays through a rename.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RepoId(pub u64);

/// `OWNER/NAME` of a repo.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RepoName(pub String);

/// Name of a crate (package name).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CrateName(pub String);

/// Path of an item inside its crate (`door::Door::open`), stable when lines move.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemPath(pub String);

/// A file, relative to the repo root.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourcePath(pub PathBuf);

/// Name of a profile (`report`, `landing`, ...).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProfileName(pub String);

/// A name a profile excuses for one check (for `bare-primitive`: a parameter or method such as `len`, `index`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AllowedName(pub String);

impl CrateName {
    /// One normal form for comparing: `-` is `_`.
    #[must_use]
    pub fn normal(&self) -> String {
        self.0.replace('-', "_")
    }
}
