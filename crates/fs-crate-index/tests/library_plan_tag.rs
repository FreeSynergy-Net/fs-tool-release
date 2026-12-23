//! Pattern: none (integration test: the per-crate tag `<crate>-vX.Y.Z` in the library release plan; kit rows of 5a).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/lp_fixture.rs"]
mod lp_fixture;
mod support;

use fs_crate_index::library_plan::plan;
use lp_fixture::{args, fixture, tmp};

fn names(v: &serde_json::Value) -> Vec<String> {
    v["crates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap().to_string())
        .collect()
}

/// The per-crate tag `<crate>-vX.Y.Z` plans ONLY that crate (its siblings go to `excluded`), at its own version.
#[test]
fn a_per_crate_tag_plans_only_its_crate() {
    let t = tmp();
    fixture(t.path(), true);
    let mut a = args(t.path());
    a.tag = "fx-base-v0.1.0".into();
    let v = plan(&a).unwrap();
    assert_eq!(names(&v), ["fx-base"]);
    let ex = v["excluded"].to_string();
    assert!(ex.contains("fx-top") && ex.contains("fx-internal"), "{ex}");
}

/// The crate of the tag is matched EXACTLY: a name that is only a prefix of a crate, or a crate that is no publishable member, is RED (no prefix match).
#[test]
fn a_per_crate_tag_matches_the_crate_name_exactly() {
    let t = tmp();
    fixture(t.path(), true);
    for tag in [
        "fx-v0.1.0",
        "fx-b-v0.1.0",
        "fx-internal-v0.1.0",
        "other-v0.1.0",
    ] {
        let mut a = args(t.path());
        a.tag = tag.into();
        let e = plan(&a).unwrap_err().to_string();
        assert!(e.contains("not a publishable crate"), "{tag}: {e}");
    }
}

/// The version of the tag is the version of THAT crate: another version is RED, and a `--only` naming another crate than the tag's is RED.
#[test]
fn a_per_crate_tag_needs_the_crate_at_its_version_and_no_other_only() {
    let t = tmp();
    fixture(t.path(), true);
    let mut a = args(t.path());
    a.tag = "fx-base-v0.2.0".into();
    assert!(plan(&a).unwrap_err().to_string().contains("version 0.1.0"));
    let mut b = args(t.path());
    b.tag = "fx-base-v0.1.0".into();
    b.only = vec!["fx-top".into()];
    assert!(plan(&b).unwrap_err().to_string().contains("releases only"));
}
