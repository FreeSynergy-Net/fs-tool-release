//! Pattern: Arrange-Act-Assert (the import path: a row is built from the crate itself, refusals are named).

#![allow(dead_code)]

mod support;

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    compare, generate_imports, path_of, ImportRow, ListedVersion, Lists, Row,
};
use support::{only_row, world, Folder};

#[test]
fn i1_an_import_row_is_built_from_the_crate_itself_with_its_recomputed_checksum() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "serde = \"1\"")]);
    let report = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new());
    let line = report
        .files
        .get(&path_of("fs-lib-a"))
        .expect("a file for fs-lib-a");
    assert!(
        line.contains(&format!("\"cksum\":\"{}\"", rows[0].sha256)),
        "{line}"
    );
    assert!(
        line.contains("\"req\":\"^1\""),
        "the dependency comes from the crate's Cargo.toml: {line}"
    );
    assert!(report.refused.is_empty(), "{:?}", report.refused);
}

#[test]
fn i2_the_same_imports_twice_and_in_another_order_give_the_same_bytes() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", ""), ("fs-lib-b", "0.2.0", "")]);
    let one = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files;
    assert!(!one.is_empty());
    let mut shuffled = rows.clone();
    shuffled.reverse();
    assert_eq!(
        one,
        generate_imports(&shuffled, &files, &Lists::default(), &BTreeMap::new()).files
    );
}

#[test]
fn i3_a_listed_checksum_that_does_not_match_the_bytes_gets_no_row() {
    let (files, mut rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    rows[0].sha256 = "0".repeat(64);
    let report = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new());
    assert!(report.files.is_empty(), "{:?}", report.files);
    assert!(
        report
            .refused
            .contains_key(&("fs-lib-a".into(), "0.1.0".into())),
        "{:?}",
        report.refused
    );
}

#[test]
fn i4_a_missing_crate_file_gets_no_row_and_is_named() {
    let rows = vec![ImportRow {
        name: "fs-lib-a".into(),
        version: "0.1.0".into(),
        sha256: "aa".into(),
    }];
    let report = generate_imports(
        &rows,
        &Folder(BTreeMap::new()),
        &Lists::default(),
        &BTreeMap::new(),
    );
    assert!(report.files.is_empty());
    assert!(report
        .refused
        .contains_key(&("fs-lib-a".into(), "0.1.0".into())));
}

#[test]
fn i5_a_row_that_exists_with_another_checksum_is_refused_never_rewritten() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let mut previous = BTreeMap::new();
    previous.insert(
        ("fs-lib-a".to_string(), "0.1.0".to_string()),
        Row::new("fs-lib-a", "0.1.0", "OTHER"),
    );
    let report = generate_imports(&rows, &files, &Lists::default(), &previous);
    assert!(
        report
            .refused
            .contains_key(&("fs-lib-a".into(), "0.1.0".into())),
        "{:?}",
        report.refused
    );
}

#[test]
fn i6_a_yank_line_writes_yanked_true_and_a_skip_line_writes_no_row() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", ""), ("fs-lib-b", "0.2.0", "")]);
    let lists = Lists {
        yanks: vec![ListedVersion {
            name: "fs-lib-a".into(),
            version: "0.1.0".into(),
            reason: "bad release".into(),
        }],
        skips: vec![ListedVersion {
            name: "fs-lib-b".into(),
            version: "0.2.0".into(),
            reason: "never wanted".into(),
        }],
        ..Lists::default()
    };
    let report = generate_imports(&rows, &files, &lists, &BTreeMap::new());
    assert!(report.files[&path_of("fs-lib-a")].contains("\"yanked\":true"));
    assert!(
        !report.files.contains_key(&path_of("fs-lib-b")),
        "{:?}",
        report.files
    );
}

#[test]
fn n1_a_name_that_is_not_ascii_is_refused_and_never_panics() {
    assert!(!fs_tool_index_generator::valid_name("fs-lib-ä"));
    assert_ne!(path_of("fs-lib-ä"), "");
    let (files, mut rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    rows[0].name = "fs-lib-ä".into();
    let report = generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new());
    assert!(report.files.is_empty());
    assert!(report
        .refused
        .contains_key(&("fs-lib-ä".to_string(), "0.1.0".to_string())));
}

#[test]
fn n5_the_same_version_twice_in_the_import_list_is_refused_the_second_time() {
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", "")]);
    let twice = vec![rows[0].clone(), rows[0].clone()];
    let report = generate_imports(&twice, &files, &Lists::default(), &BTreeMap::new());
    let text = report.files.values().next().expect("one file");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(report
        .refused
        .get(&("fs-lib-a".to_string(), "0.1.0".to_string()))
        .is_some_and(|w| w.contains("twice")));
}

#[test]
fn r1_a_dependency_without_registry_index_is_crates_io_and_one_with_our_index_has_no_registry() {
    let deps = "serde = \"1\"\nfs-x = { version = \"0.1\", registry-index = \"https://github.com/FreeSynergy-Net/fs-crates\" }\nother = { version = \"2\", registry-index = \"https://example.invalid/index\" }";
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", deps)]);
    let lists = Lists {
        own_registries: vec!["https://github.com/FreeSynergy-Net/fs-crates".to_string()],
        ..Lists::default()
    };
    let row = only_row(&generate_imports(&rows, &files, &lists, &BTreeMap::new()).files);
    let registry = |name: &str| {
        row.deps
            .iter()
            .find(|d| d.name == name)
            .expect("dep")
            .registry
            .clone()
    };
    assert_eq!(
        registry("serde").as_deref(),
        Some("https://github.com/rust-lang/crates.io-index")
    );
    assert_eq!(registry("fs-x"), None);
    assert_eq!(
        registry("other").as_deref(),
        Some("https://example.invalid/index")
    );
}

#[test]
fn r2_an_import_keeps_the_old_row_without_rust_version_and_the_feature_order_of_the_manifest() {
    let manifest = "serde = { version = \"1\", features = [\"rt\", \"macros\"] }";
    let (files, rows) = world(&[("fs-lib-a", "0.1.0", manifest)]);
    let row = only_row(&generate_imports(&rows, &files, &Lists::default(), &BTreeMap::new()).files);
    assert_eq!(row.rust_version, None);
    assert_eq!(
        row.deps[0].features,
        vec!["rt".to_string(), "macros".to_string()]
    );
    // the same set in another order is still an equal row
    let mut other = row.clone();
    other.deps[0].features.reverse();
    let a = BTreeMap::from([(path_of("fs-lib-a"), format!("{}\n", row.line()))]);
    let b = BTreeMap::from([(path_of("fs-lib-a"), format!("{}\n", other.line()))]);
    assert!(compare(&a, &b).rows_equal());
}
