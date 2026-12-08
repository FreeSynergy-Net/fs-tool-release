//! Pattern: Strategy (one rule per object; it says what it sees and never how strict that is).

use crate::finding::Findings;
use crate::names::{CheckId, Fix, Reason, RuleText};
use crate::profile::Allowed;
use crate::subject::Repo;

/// What a check needs to look. Closed set; read in one place ([`crate::audit::Audit::run`]).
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

/// Pattern: Strategy – one architecture rule as one object.
///
/// A check never reads the profile or the stock list and never picks either: it gets only what its profile excuses for it.
pub trait Check {
    /// Id in profiles, stock list and report.
    fn id(&self) -> CheckId;

    /// The rule in one sentence, with its honest limit.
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

impl<K: Check + ?Sized> Check for Box<K> {
    fn id(&self) -> CheckId {
        (**self).id()
    }
    fn rule(&self) -> RuleText {
        (**self).rule()
    }
    fn fix(&self) -> Fix {
        (**self).fix()
    }
    fn means(&self) -> Means {
        (**self).means()
    }
    fn inspect(&self, repo: &Repo, allowed: &Allowed) -> Inspection {
        (**self).inspect(repo, allowed)
    }
}
