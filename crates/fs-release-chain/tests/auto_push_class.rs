//! `auto-push`: the diff of a head as the classifier wants it, and the rows a head needs (never fewer than one).

use std::path::Path;

use fs_release_chain::auto_push::{changes_from_name_status, mark_loosened, rows_needed};
use fs_tool_allow_list::Listed;

fn data() -> fs_tool_review_depth::Data {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/review-depth.toml"),
    )
    .unwrap();
    fs_tool_review_depth::parse(&text).unwrap()
}

fn listed() -> Listed {
    Listed::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/security-list.toml"),
        "fs-module-planning",
    )
}

fn rows(names: &str, diff: &str) -> u32 {
    let mut changes = changes_from_name_status(names);
    mark_loosened(&mut changes, diff);
    rows_needed(
        &changes,
        &data(),
        &listed(),
        "FreeSynergy-Net/fs-module-planning",
        &["FreeSynergy-Net/fs-tool-release"],
    )
    .0
}

#[test]
fn name_status_lines_become_changes_with_renames_and_deletes() {
    let c = changes_from_name_status("A\tsheet/a.toml\nM\tsrc/b.rs\nD\told.rs\nR100\tx.rs\ty.rs\n");
    assert_eq!(c.len(), 4);
    assert_eq!(c[3].path, "y.rs");
    assert_eq!(c[3].old_path.as_deref(), Some("x.rs"));
    assert!(changes_from_name_status("").is_empty());
}

#[test]
fn a_docs_only_head_still_needs_one_row_and_code_needs_at_least_one() {
    assert_eq!(rows("M\tCHECKLIST.md\n", ""), 1);
    assert!(rows("M\tsrc/lib.rs\n", "") >= 1);
    assert_eq!(rows("", ""), 1, "an empty diff is looked at by a person");
}

#[test]
fn a_security_path_or_a_loosened_test_demands_two_rows() {
    assert_eq!(rows("M\tCLAUDE.md\n", ""), 2);
    assert_eq!(rows("M\t.github/workflows/check.yml\n", ""), 2);
    let removed = "+++ b/tests/a.rs\n-#[test]\n-fn old() {}\n";
    assert_eq!(rows("M\ttests/a.rs\n", removed), 2);
    let ignored = "+++ b/tests/a.rs\n+#[ignore]\n";
    assert_eq!(rows("M\ttests/a.rs\n", ignored), 2);
}

#[test]
fn a_test_removed_in_another_file_does_not_loosen_this_one() {
    let removed = "+++ b/tests/other.rs\n-#[test]\n";
    assert_eq!(
        rows("M\tsrc/lib.rs\n", removed),
        rows("M\tsrc/lib.rs\n", "")
    );
}
