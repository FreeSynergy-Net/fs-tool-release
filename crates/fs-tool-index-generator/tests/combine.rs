//! Pattern: Arrange-Act-Assert (one index from two sources: the imported old versions and the attested new ones; a crate may have rows from
//! both, one file per crate, sorted; a version in both is red and the imported row stays).

use std::collections::BTreeMap;

use fs_tool_index_generator::{combine, path_of, ImportReport, Report, Row};

fn row(name: &str, vers: &str, cksum: &str) -> Row {
    Row {
        name: name.into(),
        vers: vers.into(),
        cksum: cksum.into(),
        yanked: false,
        deps: Vec::new(),
        features: BTreeMap::new(),
        features2: BTreeMap::new(),
        rust_version: None,
        links: None,
    }
}

fn attested(rows: Vec<Row>) -> Report {
    let mut report = Report::default();
    for r in rows {
        report.rows.entry(r.name.clone()).or_default().push(r);
    }
    report
}

fn imported(rows: Vec<Row>) -> ImportReport {
    let mut report = ImportReport::default();
    for r in rows {
        report.rows.entry(r.name.clone()).or_default().push(r);
    }
    report
}

#[test]
fn c1_a_crate_with_imported_and_attested_versions_is_one_sorted_file() {
    let both = combine(
        attested(vec![
            row("fs-lib-a", "0.10.0", "cc"),
            row("fs-lib-b", "1.0.0", "dd"),
        ]),
        imported(vec![
            row("fs-lib-a", "0.2.0", "aa"),
            row("fs-lib-a", "0.9.0", "bb"),
        ]),
    );
    assert!(both.red.is_empty(), "{:?}", both.red);
    let file = both.files.get(&path_of("fs-lib-a")).expect("one file");
    let order: Vec<&str> = file
        .lines()
        .map(|l| {
            l.split("\"vers\":\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .expect("vers")
        })
        .collect();
    assert_eq!(
        order,
        ["0.2.0", "0.9.0", "0.10.0"],
        "semver order, not text order"
    );
    assert!(both.files.contains_key(&path_of("fs-lib-b")));
    assert_eq!(both.files.len(), 2);
}

#[test]
fn c2_a_version_in_both_is_red_and_the_imported_row_stays() {
    let both = combine(
        attested(vec![row("fs-lib-a", "0.2.0", "NEW")]),
        imported(vec![row("fs-lib-a", "0.2.0", "OLD")]),
    );
    assert!(
        both.red.values().any(|why| why.contains("both")),
        "{:?}",
        both.red
    );
    let file = both.files.get(&path_of("fs-lib-a")).expect("file");
    assert!(file.contains("OLD") && !file.contains("NEW"), "{file}");
    assert_eq!(file.lines().count(), 1);
}

#[test]
fn c3_an_import_that_got_no_row_is_red_by_name_and_version() {
    let mut imp = imported(vec![]);
    imp.refused
        .insert(("fs-lib-a".into(), "0.1.0".into()), "no crate file".into());
    let both = combine(attested(vec![]), imp);
    assert_eq!(
        both.red.get("fs-lib-a 0.1.0").map(String::as_str),
        Some("no crate file")
    );
    assert!(both.files.is_empty());
}
