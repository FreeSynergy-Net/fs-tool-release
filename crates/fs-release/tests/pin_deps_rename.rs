//! Pattern: Arrange-Act-Assert (the command `pin-deps`: a retired crate name becomes the new name, asking for an old name is refused, the live new names are a subset of the retired list).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use fs_release::pin_deps::{edit as edit_with, run, PinDepsArgs};

fn set(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| ((*a).into(), (*b).into()))
        .collect()
}

fn tree(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("Cargo.toml"), "[dependencies]\nfs-rpc = \"0.7.0\"\n").unwrap();
    d
}

fn args(dir: &Path) -> PinDepsArgs {
    PinDepsArgs {
        dir: dir.to_path_buf(),
        set: vec![],
        check: false,
    }
}

fn retired() -> BTreeMap<String, String> {
    [
        ("fs-types", "fs-kernel-types"),
        ("fs-interfaces", "fs-kernel-interfaces"),
    ]
    .iter()
    .map(|(a, b)| ((*a).into(), (*b).into()))
    .collect()
}

const OLD: &str = r#"[dependencies]
fs-types = { version = "0.1", registry = "freesynergy" }
fs-interfaces = { package = "fs-interfaces", version = "0.7.0" }

[dependencies.fs-types-x]
version = "0.1.0"

[features]
conformance = ["dep:fs-types", "fs-types/conformance", "fs-types?/x", "fs-types-x/y"]
"#;

#[test]
fn a_retired_name_becomes_the_new_name_with_the_minimum_and_its_feature_strings() {
    let e = edit_with(
        OLD,
        &set(&[
            ("fs-kernel-types", "0.2.5"),
            ("fs-kernel-interfaces", "0.8.6"),
        ]),
        &retired(),
    );
    assert!(
        e.text
            .contains(r#"fs-kernel-types = { version = "0.2.5", registry = "freesynergy" }"#),
        "{}",
        e.text
    );
    assert!(
        e.text
            .contains(r#"fs-interfaces = { package = "fs-kernel-interfaces", version = "0.8.6" }"#),
        "{}",
        e.text
    );
    assert!(e.text.contains(r#""dep:fs-kernel-types", "fs-kernel-types/conformance", "fs-kernel-types?/x", "fs-types-x/y""#), "{}", e.text);
    assert!(
        e.text
            .contains("[dependencies.fs-types-x]\nversion = \"0.1.0\""),
        "a crate that only shares the prefix stays"
    );
    assert_eq!(e.renamed.len(), 2, "{:?}", e.renamed);
}

#[test]
fn a_dependencies_table_of_a_retired_name_is_renamed_too() {
    let t = "[dependencies.fs-types]\nversion = \"0.1\"\nregistry = \"freesynergy\"\n\n[dependencies.fs-ob]\npackage = \"fs-interfaces\"\nversion = \"0.7.0\"\n";
    let e = edit_with(
        t,
        &set(&[
            ("fs-kernel-types", "0.2.5"),
            ("fs-kernel-interfaces", "0.8.6"),
        ]),
        &retired(),
    );
    assert!(
        e.text
            .contains("[dependencies.fs-kernel-types]\nversion = \"0.2.5\""),
        "{}",
        e.text
    );
    assert!(
        e.text
            .contains("package = \"fs-kernel-interfaces\"\nversion = \"0.8.6\""),
        "{}",
        e.text
    );
}

#[test]
fn asking_for_a_retired_name_is_refused() {
    let d = tree("pin-deps-retired");
    let mut a = args(&d);
    a.set = vec!["fs-types=0.2.5".into()];
    assert_eq!(
        run(&a),
        2,
        "fs-types is the pointer crate: ask for fs-kernel-types"
    );
    a.set = vec!["fs-interfaces=0.8.6".into()];
    assert_eq!(run(&a), 2);
}

#[test]
fn every_live_new_name_is_a_new_name_of_the_retired_list() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
    let retired = fs::read_to_string(data.join("retired-crate-names.tsv")).unwrap();
    let news: Vec<&str> = retired
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').nth(1))
        .collect();
    let live = fs::read_to_string(data.join("pin-deps-new-names.txt")).unwrap();
    for name in live
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        assert!(
            news.contains(&name),
            "{name} is no new name of data/retired-crate-names.tsv"
        );
    }
}
