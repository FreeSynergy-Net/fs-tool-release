//! Pattern: Specification – check `tracked-lock`: a library repo tracks a `Cargo.lock` before its TAG rows (ruling of the advisors; the semver job of a release
//! fails without one, as fs-format-appstream v0.1.0 did).
//!
//! The input is the list of tracked files of the tagged commit (`git ls-tree -r --name-only <tag>`, one path per line); the check never reads the disk.

use crate::Refusal;

/// The name of the check.
pub const NAME: &str = "tracked-lock";

/// Checks that the root `Cargo.lock` is among the tracked files.
///
/// # Errors
/// The root `Cargo.lock` is not tracked (a lock deeper in the tree does not count).
pub fn check(tracked_files: &str) -> Result<(), Refusal> {
    // The line is compared exactly: only a trailing carriage return (a file list with Windows line ends) is stripped, so `Cargo.lock ` or ` Cargo.lock` is another file.
    if tracked_files
        .lines()
        .any(|line| line.strip_suffix('\r').unwrap_or(line) == "Cargo.lock")
    {
        return Ok(());
    }
    Err(Refusal {
        check: NAME,
        reason: "the repo tracks no Cargo.lock at its root: commit one before the TAG rows"
            .to_string(),
    })
}
