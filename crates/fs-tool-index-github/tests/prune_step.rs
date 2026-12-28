//! Pattern: Arrange-Act-Assert (the pruning step of a run: no locks = untouched, empty locks = red, locks = the rule).

use fs_tool_index_generator::{DroppedRow, Locked, Report, Row};
use fs_tool_index_github::{prune_run, RunError};

fn report() -> Report {
    let mut r = Report::default();
    for v in ["1.0.0", "1.1.0"] {
        r.rows
            .entry("a".to_string())
            .or_default()
            .push(Row::new("a", v, "aa"));
    }
    r
}

#[test]
fn s1_without_locks_the_report_is_untouched() {
    let (out, dropped) = prune_run(report(), None).expect("ok");
    assert_eq!((out.rows["a"].len(), dropped.len()), (2, 0));
}

#[test]
fn s2_locks_that_name_nothing_are_red_never_an_empty_keep_set() {
    let err = prune_run(report(), Some(&Locked::default())).expect_err("red");
    assert!(matches!(err, RunError::Red(_)), "{err}");
}

#[test]
fn s3_with_locks_the_rule_runs_and_the_dropped_versions_are_counted() {
    let mut l = Locked::default();
    l.add_lock("[[package]]\nname = \"other\"\nversion = \"1.0.0\"\n")
        .unwrap();
    let (out, dropped) = prune_run(report(), Some(&l)).expect("ok");
    assert_eq!((out.rows["a"].len(), dropped.len()), (1, 1));
    assert_eq!(
        dropped,
        [DroppedRow {
            name: "a".into(),
            version: "1.0.0".into(),
            sha256: "aa".into()
        }]
    );
}
