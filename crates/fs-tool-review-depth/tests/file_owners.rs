//! Pattern: Arrange-Act-Assert (cut tool split R6.1: `data/file-owners.toml` names ONE owner for every file of `data/`, so the split moves each file to exactly one repo).

use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn listed() -> Vec<(String, String)> {
    let text =
        std::fs::read_to_string(root().join("data/file-owners.toml")).expect("file-owners.toml");
    let doc: toml::Table = text.parse().expect("parses");
    doc["file"]
        .as_array()
        .expect("[[file]] rows")
        .iter()
        .map(|r| {
            (
                r["name"].as_str().expect("name").to_owned(),
                r["owner"].as_str().expect("owner").to_owned(),
            )
        })
        .collect()
}

#[test]
fn every_file_of_data_has_exactly_one_owner_and_every_owner_row_is_a_file() {
    let rows = listed();
    let names: BTreeSet<&str> = rows.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(names.len(), rows.len(), "a file is listed twice");
    let mut files = BTreeSet::new();
    for entry in std::fs::read_dir(root().join("data")).expect("data/") {
        let name = entry
            .expect("entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        if name != "file-owners.toml" {
            files.insert(name);
        }
    }
    let files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let unlisted: Vec<_> = files.difference(&names).collect();
    let missing: Vec<_> = names.difference(&files).collect();
    assert!(
        unlisted.is_empty(),
        "files of data/ with no owner: {unlisted:?}"
    );
    assert!(
        missing.is_empty(),
        "owner rows of files that do not exist: {missing:?}"
    );
}

#[test]
fn an_owner_is_ci_release_or_shared() {
    for (name, owner) in listed() {
        assert!(
            ["ci", "release", "shared"].contains(&owner.as_str()),
            "{name}: owner `{owner}`"
        );
    }
}

#[test]
fn old_ways_has_no_file_and_no_row() {
    assert!(!root().join("data/old-ways.toml").exists());
    assert!(listed().iter().all(|r| r.0 != "old-ways.toml"));
}
