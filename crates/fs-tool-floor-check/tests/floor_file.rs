//! Red corpus of the floor gate, the data file is refused: one test per rule.

use std::fmt::Write as _;

use fs_tool_floor_check::floor;

// ---- the floor file is refused ----

fn refused(text: &str) -> String {
    floor::parse(text).unwrap_err()
}

const ROW: &str =
    "[[floor]]\ncrate = \"fs-a\"\nfirst_good = \"1.0.0\"\nreason = \"r\"\nadvisory = \"a\"\n";

#[test]
fn floor_duplicate_crate_refused() {
    assert!(refused(&format!("changed_by = \"x\"\n{ROW}{ROW}")).contains("more than one"));
}

#[test]
fn floor_range_refused() {
    assert!(refused(&ROW_WITH("first_good", ">=1.0.0")).contains("not one full semver"));
}

#[test]
fn floor_partial_version_refused() {
    assert!(refused(&ROW_WITH("first_good", "1.0")).contains("not one full semver"));
}

#[test]
fn floor_prerelease_refused() {
    assert!(refused(&ROW_WITH("first_good", "1.0.0-rc.1")).contains("pre-release"));
}

#[test]
fn floor_missing_reason_refused() {
    let text = "changed_by = \"x\"\n[[floor]]\ncrate = \"fs-a\"\nfirst_good = \"1.0.0\"\nadvisory = \"a\"\n";
    assert!(refused(text).contains("`reason` is missing"));
}

#[test]
fn floor_empty_reason_refused() {
    assert!(refused(&ROW_WITH("reason", " ")).contains("`reason` is empty"));
}

#[test]
fn floor_missing_changed_by_refused() {
    assert!(refused(ROW).contains("`changed_by` is missing"));
}

#[test]
fn floor_empty_changed_by_refused() {
    assert!(refused(&format!("changed_by = \"\"\n{ROW}")).contains("`changed_by` is empty"));
}

#[test]
fn floor_unknown_key_refused() {
    assert!(
        refused(&format!("changed_by = \"x\"\n{ROW}since = \"2026\"\n"))
            .contains("unknown key `since`")
    );
}

#[test]
fn floor_unknown_top_key_refused() {
    assert!(
        refused(&format!("changed_by = \"x\"\nextra = 1\n{ROW}")).contains("unknown top-level key")
    );
}

#[test]
fn floor_foreign_crate_refused() {
    assert!(refused(&ROW_WITH("crate", "serde")).contains("not one of ours"));
}

#[allow(non_snake_case)]
fn ROW_WITH(key: &str, value: &str) -> String {
    let mut out = String::from("changed_by = \"x\"\n[[floor]]\n");
    for (k, v) in [
        ("crate", "fs-a"),
        ("first_good", "1.0.0"),
        ("reason", "r"),
        ("advisory", "a"),
    ] {
        let v = if k == key { value } else { v };
        writeln!(out, "{k} = \"{v}\"").unwrap();
    }
    out
}
