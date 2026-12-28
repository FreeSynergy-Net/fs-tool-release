//! Pattern: Arrange-Act-Assert (a pruned index against the full reference: a reference-only row is accepted only when the dropped list names it with its checksum).

use std::collections::BTreeMap;

use fs_tool_index_generator::{compare_pruned, path_of, Expected};

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn folder(rows: &[(&str, &str, &str)]) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for (name, vers, sum) in rows {
        let line = format!(
            "{{\"name\":\"{name}\",\"vers\":\"{vers}\",\"deps\":[],\"cksum\":\"{sum}\",\"features\":{{}},\"yanked\":false}}\n"
        );
        out.entry(path_of(name)).or_default().push_str(&line);
    }
    out
}

fn dropped(name: &str, version: &str, sha256: &str) -> Expected {
    Expected {
        name: name.into(),
        version: version.into(),
        sha256: sha256.into(),
    }
}

fn reference() -> BTreeMap<String, String> {
    folder(&[("fs-lib-a", "1.0.0", A), ("fs-lib-a", "1.1.0", B)])
}

fn generated() -> BTreeMap<String, String> {
    folder(&[("fs-lib-a", "1.1.0", B)])
}

#[test]
fn g1_a_listed_reference_only_row_is_equal_and_counted() {
    let r = compare_pruned(
        &generated(),
        &reference(),
        &[],
        &[dropped("fs-lib-a", "1.0.0", A)],
    );
    assert!(r.rows_equal(), "{:?}", r.differing_rows);
    assert_eq!((r.rows, r.reference_rows, r.dropped_rows), (1, 2, 1));
}

#[test]
fn g2_a_reference_only_row_that_is_not_listed_is_a_difference() {
    let r = compare_pruned(&generated(), &reference(), &[], &[]);
    assert!(!r.rows_equal());
    assert_eq!(
        r.differing_rows,
        [("fs-lib-a".to_string(), "1.0.0".to_string())]
    );
}

#[test]
fn g3_a_listed_row_that_the_generated_index_holds_is_stale_and_red() {
    let r = compare_pruned(
        &reference(),
        &reference(),
        &[],
        &[dropped("fs-lib-a", "1.0.0", A)],
    );
    assert!(!r.rows_equal());
    assert!(
        r.differing_rows
            .iter()
            .any(|(_, why)| why.contains("stale")),
        "{:?}",
        r.differing_rows
    );
}

#[test]
fn g4_a_listed_row_with_another_checksum_than_the_reference_is_red() {
    let r = compare_pruned(
        &generated(),
        &reference(),
        &[],
        &[dropped("fs-lib-a", "1.0.0", B)],
    );
    assert!(!r.rows_equal());
    assert!(r
        .differing_rows
        .iter()
        .any(|(_, why)| why.contains("another checksum")));
}

#[test]
fn g5_a_listed_row_that_the_reference_does_not_hold_and_a_double_are_red() {
    let r = compare_pruned(
        &generated(),
        &reference(),
        &[],
        &[dropped("fs-lib-a", "9.9.9", A)],
    );
    assert!(!r.rows_equal());
    assert!(r
        .differing_rows
        .iter()
        .any(|(_, why)| why.contains("does not hold")));
    let twice = [
        dropped("fs-lib-a", "1.0.0", A),
        dropped("fs-lib-a", "1.0.0", A),
    ];
    let r = compare_pruned(&generated(), &reference(), &[], &twice);
    assert!(!r.rows_equal());
    assert!(r
        .differing_rows
        .iter()
        .any(|(_, why)| why.contains("twice")));
}

#[test]
fn g6_a_wrong_row_among_the_kept_ones_is_still_a_difference() {
    let wrong = folder(&[("fs-lib-a", "1.1.0", A)]);
    let r = compare_pruned(
        &wrong,
        &reference(),
        &[],
        &[dropped("fs-lib-a", "1.0.0", A)],
    );
    assert!(!r.rows_equal());
    assert_eq!(
        r.differing_rows,
        [("fs-lib-a".to_string(), "1.1.0".to_string())]
    );
}

#[test]
fn g7_an_empty_generated_folder_is_never_equal_even_when_everything_is_listed() {
    let all = [
        dropped("fs-lib-a", "1.0.0", A),
        dropped("fs-lib-a", "1.1.0", B),
    ];
    let r = compare_pruned(&BTreeMap::new(), &reference(), &[], &all);
    assert!(!r.rows_equal());
}
