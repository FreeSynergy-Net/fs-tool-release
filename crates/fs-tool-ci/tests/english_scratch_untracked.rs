//! The name rule skips the scratch folder `.test-tmp` at the root, so nothing may be tracked there.
//!
//! Pattern: Conformance row (a tracked file under the skipped folder would never be checked by the name rule).

use std::path::Path;
use std::process::Command;

#[test]
fn no_tracked_path_is_under_the_scratch_folder_of_the_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["ls-files", "--", ".test-tmp"])
        .output();
    // Not a git checkout (a source archive): nothing is tracked, so nothing can hide there.
    let Ok(out) = out else { return };
    if !out.status.success() {
        return;
    }
    let tracked = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        tracked.trim(),
        "",
        "files are tracked under .test-tmp/: the name rule skips that folder, so they would never be checked"
    );
}
