//! Pattern: Arrange-Act-Assert (kit rows: after the registry switch (R5) the lock of a conversion head names the sparse index of the Repository as the source
//! of our registry; the guard asks the checksum from the index as before, so it is no pin, and another checksum still is).

use fs_release_chain::frozen_conversion::{RegistryIndex, OUR_REGISTRY_SPARSE};
use fs_release_chain::frozen_repos::{refusals_indexed, FileChange, FrozenRepo, Head, Reason};

const CONVERTED: Head = Head {
    sheet: true,
    manifest_left: true,
    lock_left: true,
};

/// A registry that knows `fs-kernel-types 0.1.12` with the checksum `aa`.
struct Index;

impl RegistryIndex for Index {
    fn checksum(&self, name: &str, version: &str) -> Result<Option<String>, String> {
        Ok((name == "fs-kernel-types" && version == "0.1.12").then(|| "aa".to_string()))
    }
}

fn entry() -> FrozenRepo {
    FrozenRepo {
        name: "fs-module-demo".into(),
        class: "sheet+natives".into(),
        since: "2026-12-24".into(),
        value_switches: Vec::new(),
    }
}

fn change(path: &str, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        path: path.into(),
        old: old.map(str::to_string),
        new: new.map(str::to_string),
    }
}

const MANIFEST: &str = "[package]\nname = \"fs-demo-natives\"\nversion = \"0.1.0\"\n\n[dependencies]\nfs-kernel-types = { version = \"0.1.12\", registry = \"freesynergy\" }\n";

fn lock(sum: &str) -> String {
    format!(
        "[[package]]\nname = \"fs-demo-natives\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"fs-kernel-types\"\nversion = \"0.1.12\"\nsource = \"{OUR_REGISTRY_SPARSE}\"\nchecksum = \"{sum}\"\n"
    )
}

fn ask(sum: &str) -> Vec<Reason> {
    let changes = vec![
        change(
            "crates/fs-demo-service/Cargo.toml",
            Some("[package]\nname = \"fs-demo-service\"\nversion = \"0.1.0\"\n"),
            None,
        ),
        change("crates/fs-demo-natives/Cargo.toml", None, Some(MANIFEST)),
        change("Cargo.lock", Some("version = 4\n"), Some(&lock(sum))),
    ];
    refusals_indexed(&entry(), &changes, CONVERTED, Some(&Index))
}

#[test]
fn a_package_of_the_sparse_index_lands_like_one_of_the_old_index() {
    assert_eq!(ask("aa"), []);
}

#[test]
fn another_checksum_for_the_sparse_index_is_still_a_pin() {
    assert!(ask("bb").contains(&Reason::Pin("Cargo.lock".into())));
}
