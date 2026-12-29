//! Pattern: Arrange-Act-Assert (what a pruned run keeps besides the locks: the served rows stay and never change, the dropped versions are remembered).

use std::collections::BTreeMap;

use fs_tool_index_generator::{prune, DroppedRow, Locked, Report, Row};
use fs_tool_index_github::{dropped_list, guards, keep_set, Pruning, RunError};

fn row(name: &str, vers: &str, sum: &str) -> Row {
    Row::new(name, vers, sum)
}

fn map(rows: &[Row]) -> BTreeMap<(String, String), Row> {
    rows.iter()
        .map(|r| ((r.name.clone(), r.vers.clone()), r.clone()))
        .collect()
}

fn dropped(name: &str, version: &str, sha256: &str) -> DroppedRow {
    DroppedRow {
        name: name.into(),
        version: version.into(),
        sha256: sha256.into(),
    }
}

fn lock_of(name: &str, vers: &str) -> Locked {
    let mut l = Locked::default();
    l.add_lock(&format!(
        "[[package]]\nname = \"{name}\"\nversion = \"{vers}\"\n"
    ))
    .unwrap();
    l
}

#[test]
fn k1_without_a_pruning_the_guards_are_the_old_index() {
    let g = guards(map(&[row("a", "1.0.0", "aa")]), None).expect("ok");
    assert_eq!(g.previous.len(), 1);
    assert_eq!(g.required.len(), 1);
}

#[test]
fn k2_a_served_row_is_required_and_held_even_when_no_lock_names_it_and_a_newer_one_exists() {
    let mut p = Pruning::new(lock_of("other", "1.0.0"));
    p.served = map(&[row("a", "1.0.0", "aa")]);
    let g = guards(BTreeMap::new(), Some(&p)).expect("ok");
    assert!(g.required.contains(&("a".to_string(), "1.0.0".to_string())));
    let mut report = Report::default();
    for v in ["1.0.0", "1.1.0"] {
        report
            .rows
            .entry("a".to_string())
            .or_default()
            .push(row("a", v, "aa"));
    }
    let (out, dropped_now) = prune(report, &keep_set(&p));
    assert_eq!(
        out.rows["a"].len(),
        2,
        "the served 1.0.0 stays beside the newest"
    );
    assert_eq!(dropped_now, Vec::<(String, String)>::new());
}

#[test]
fn k3_a_served_row_with_another_checksum_than_the_old_index_is_red() {
    let mut p = Pruning::new(lock_of("other", "1.0.0"));
    p.served = map(&[row("a", "1.0.0", "bb")]);
    let err = guards(map(&[row("a", "1.0.0", "aa")]), Some(&p)).expect_err("red");
    assert!(matches!(err, RunError::Red(_)), "{err}");
}

#[test]
fn k4_a_remembered_dropped_version_is_a_checksum_memory_and_never_required() {
    let mut p = Pruning::new(lock_of("other", "1.0.0"));
    p.remembered = vec![dropped("a", "0.9.0", "cc")];
    let g = guards(BTreeMap::new(), Some(&p)).expect("ok");
    assert_eq!(
        g.previous[&("a".to_string(), "0.9.0".to_string())].cksum,
        "cc"
    );
    assert_eq!(
        g.required.len(),
        0,
        "a dropped version may be gone for good"
    );
}

#[test]
fn k5_a_remembered_version_with_another_checksum_than_a_known_row_is_red() {
    let mut p = Pruning::new(lock_of("other", "1.0.0"));
    p.remembered = vec![dropped("a", "0.9.0", "cc")];
    let err = guards(map(&[row("a", "0.9.0", "dd")]), Some(&p)).expect_err("red");
    assert!(err.to_string().contains("another checksum"), "{err}");
}

#[test]
fn k6_the_dropped_list_is_the_old_and_the_new_ones_without_what_this_run_keeps() {
    let mut p = Pruning::new(lock_of("other", "1.0.0"));
    p.remembered = vec![dropped("a", "0.8.0", "aa"), dropped("a", "0.9.0", "bb")];
    let mut kept = Report::default();
    kept.rows
        .entry("a".to_string())
        .or_default()
        .push(row("a", "0.9.0", "bb"));
    let list = dropped_list(Some(&p), &kept, vec![dropped("b", "1.0.0", "cc")]).expect("ok");
    assert_eq!(
        list,
        [dropped("a", "0.8.0", "aa"), dropped("b", "1.0.0", "cc")]
    );
    assert_eq!(
        dropped_list(None, &kept, Vec::new()).expect("ok"),
        Vec::<DroppedRow>::new()
    );
}

#[test]
fn k7_held_versions_do_not_make_an_empty_lock_set_look_read() {
    let mut p = Pruning::new(Locked::default());
    p.served = map(&[row("a", "1.0.0", "aa")]);
    assert_eq!(keep_set(&p).len(), 0, "no lock names a version");
}

#[test]
fn k8_the_same_version_remembered_and_dropped_now_with_two_checksums_is_red() {
    let mut p = Pruning::new(lock_of("other", "1.0.0"));
    p.remembered = vec![dropped("a", "0.9.0", "aa")];
    let err = dropped_list(
        Some(&p),
        &Report::default(),
        vec![dropped("a", "0.9.0", "bb")],
    )
    .expect_err("red");
    assert!(err.to_string().contains("two checksums"), "{err}");
    let same = dropped_list(
        Some(&p),
        &Report::default(),
        vec![dropped("a", "0.9.0", "aa")],
    );
    assert_eq!(
        same.expect("the same checksum twice is one row"),
        [dropped("a", "0.9.0", "aa")]
    );
}
