//! Pattern: Specification (one predicate, "may this version step break?"; the ONLY place where the release type of the semver gate comes from).
//!
//! Cargo's caret rule decides: 0.x -> a minor step may break, 0.0.x -> every step, from 1.0 only a major step. Fail closed: no published version, a version that
//! did not go up, or a pre-release on either side never allows a break.

use semver::{Version, VersionReq};

/// True if `new` may break compared with everything in `published` (yanked versions included: a lock file can still hold them).
/// `new` itself is not a prior version: a run after `new` was published (a re-run, the early signal of a branch whose release is out) judges the step the same way as before.
#[must_use]
pub fn may_break(published: &[Version], new: &Version) -> bool {
    published
        .iter()
        .filter(|v| *v != new)
        .max()
        .is_some_and(|prior| {
            new.pre.is_empty()
                && prior.pre.is_empty()
                && new > prior
                && VersionReq::parse(&format!("^{prior}")).is_ok_and(|caret| !caret.matches(new))
        })
}

#[cfg(test)]
mod tests {
    use super::may_break;
    use semver::Version;

    fn v(text: &str) -> Version {
        text.parse().unwrap()
    }

    #[test]
    fn a_published_new_version_is_not_its_own_prior() {
        // 0.8.6 is the newest before 0.9.0; once 0.9.0 itself is in the registry the step 0.8 -> 0.9 is still a breaking step (the run is `major`)
        assert!(may_break(&[v("0.8.5"), v("0.8.6")], &v("0.9.0")));
        assert!(may_break(
            &[v("0.8.5"), v("0.8.6"), v("0.9.0")],
            &v("0.9.0")
        ));
    }

    #[test]
    fn a_step_that_did_not_go_up_and_a_compatible_step_never_break() {
        assert!(!may_break(&[v("0.8.6"), v("0.9.0")], &v("0.8.7")));
        assert!(!may_break(&[v("0.8.5"), v("0.8.6")], &v("0.8.7")));
        assert!(!may_break(&[v("0.9.0")], &v("0.9.0")));
        assert!(!may_break(&[], &v("0.9.0")));
    }
}
