//! Pattern: Arrange-Act-Assert (the pruning step of a run: no locks = untouched, empty locks = red, locks = the rule).

use fs_tool_index_generator::{Class, DroppedRow, Locked, Report, Row};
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
    let (out, dropped, unserved) = prune_run(report(), None).expect("ok");
    assert_eq!(
        (out.rows["a"].len(), dropped.len(), unserved.len()),
        (2, 0, 0)
    );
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
    let (out, dropped, unserved) = prune_run(report(), Some(&l)).expect("ok");
    assert_eq!(
        (out.rows["a"].len(), dropped.len(), unserved.len()),
        (1, 1, 0)
    );
    assert_eq!(
        dropped,
        [DroppedRow {
            name: "a".into(),
            version: "1.0.0".into(),
            sha256: "aa".into()
        }]
    );
}

#[test]
fn s4_a_new_attested_version_pruned_before_serving_is_a_named_line_not_a_dropped_entry() {
    // x.y.0 and x.y.1 are both new in this run (class attested), no lock names either: 0.2.0 is pruned (the newest of its series stays) and was never served
    let attested = Class::Attested {
        repository: "Org/e".into(),
        tag: "v0.2.0".into(),
        signer_commit: "0".repeat(40),
    };
    let mut r = Report::default();
    for v in ["0.2.0", "0.2.1"] {
        r.rows
            .entry("e".to_string())
            .or_default()
            .push(Row::new("e", v, "ee"));
        r.classes
            .insert(("e".to_string(), v.to_string()), attested.clone());
    }
    let mut l = Locked::default();
    l.add_lock("[[package]]\nname = \"other\"\nversion = \"1.0.0\"\n")
        .unwrap();
    let (out, dropped, unserved) = prune_run(r, Some(&l)).expect("ok");
    assert_eq!(out.rows["e"].len(), 1);
    assert!(dropped.is_empty(), "no entry for a version no index served");
    assert_eq!(
        unserved,
        ["pruned before serving: e 0.2.0 (newer 0.2.1)".to_string()]
    );
}
