//! Pattern: Specification (one predicate, "may this version step break?"; the ONLY place where the release type of the semver gate comes from).
//!
//! Cargo's caret rule decides: 0.x -> a minor step may break, 0.0.x -> every step, from 1.0 only a major step. Fail closed: no published version, a version that
//! did not go up, or a pre-release on either side never allows a break.

use semver::{Version, VersionReq};

/// True if `new` may break compared with everything in `published` (yanked versions included: a lock file can still hold them).
#[must_use]
pub fn may_break(published: &[Version], new: &Version) -> bool {
    published.iter().max().is_some_and(|prior| {
        new.pre.is_empty()
            && prior.pre.is_empty()
            && new > prior
            && VersionReq::parse(&format!("^{prior}")).is_ok_and(|caret| !caret.matches(new))
    })
}
