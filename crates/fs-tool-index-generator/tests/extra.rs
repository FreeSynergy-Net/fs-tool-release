//! Pattern: Arrange-Act-Assert (the extra import list: named rows next to the import list, each one proven against the old index at its own commit).

use fs_tool_index_generator::ImportRow;

mod support_extra;

use support_extra::*;

#[test]
fn e1_a_proven_row_becomes_one_import_row() {
    let rows = check(&[row()], &[], &History::new()).unwrap();
    assert_eq!(
        rows,
        vec![ImportRow {
            name: "fs-kernel-scene-stage".into(),
            version: "0.11.0".into(),
            sha256: SUM.into()
        }]
    );
}

#[test]
fn e2_a_checksum_the_old_index_does_not_hold_at_that_commit_is_refused() {
    let mut wrong = row();
    wrong.sha256 = "0".repeat(64);
    let refused = check(&[wrong], &[], &History::new()).unwrap_err();
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused.values().next().unwrap().contains("checksum"),
        "{refused:?}"
    );
}

#[test]
fn e3_a_version_the_old_index_does_not_hold_at_that_commit_is_refused() {
    let mut other = row();
    other.version = "0.12.0".into();
    let refused = check(&[other], &[], &History::new()).unwrap_err();
    assert!(
        refused
            .values()
            .next()
            .unwrap()
            .contains("not in the old index"),
        "{refused:?}"
    );
}

#[test]
fn e4_a_row_that_is_also_in_the_import_list_is_refused() {
    let import = ImportRow {
        name: "fs-kernel-scene-stage".into(),
        version: "0.11.0".into(),
        sha256: SUM.into(),
    };
    let refused = check(&[row()], &[import], &History::new()).unwrap_err();
    assert!(
        refused.values().next().unwrap().contains("import list"),
        "{refused:?}"
    );
}

#[test]
fn e5_a_commit_outside_source_and_freeze_is_refused() {
    for commit in [SOURCE, OUTSIDE] {
        let mut at = row();
        at.index_commit = commit.into();
        let mut history = History::new();
        history.lines.insert(
            (commit.to_owned(), at.name.clone(), at.version.clone()),
            SUM.into(),
        );
        let refused = check(&[at], &[], &history).unwrap_err();
        assert!(
            refused.values().next().unwrap().contains("between"),
            "{commit}: {refused:?}"
        );
    }
}

#[test]
fn e6_the_freeze_commit_itself_is_allowed_but_not_the_source_commit() {
    let mut at_freeze = row();
    at_freeze.index_commit = FREEZE.into();
    let mut history = History::new();
    history.lines.insert(
        (
            FREEZE.to_owned(),
            at_freeze.name.clone(),
            at_freeze.version.clone(),
        ),
        SUM.into(),
    );
    assert!(check(&[at_freeze], &[], &history).is_ok());
}

#[test]
fn e7_an_unreadable_old_index_fails_closed() {
    let mut history = History::new();
    history.broken = true;
    let refused = check(&[row()], &[], &history).unwrap_err();
    assert_eq!(refused.len(), 1, "{refused:?}");
}

#[test]
fn e8_the_same_row_twice_is_refused() {
    let refused = check(&[row(), row()], &[], &History::new()).unwrap_err();
    assert!(
        refused.values().any(|why| why.contains("twice")),
        "{refused:?}"
    );
}

#[test]
fn e11_a_commit_before_the_source_and_one_after_the_freeze_are_each_refused_on_their_own() {
    for (commit, why) in [(EARLIER, "before the source"), (LATER, "after the freeze")] {
        let mut at = row();
        at.index_commit = commit.into();
        let mut history = History::new();
        history.lines.insert(
            (commit.to_owned(), at.name.clone(), at.version.clone()),
            SUM.into(),
        );
        let refused = check(&[at], &[], &history).unwrap_err();
        assert!(
            refused.values().next().unwrap().contains("between"),
            "{why}: {refused:?}"
        );
    }
}

#[test]
fn e13_a_row_built_by_hand_with_a_bad_shape_is_refused_by_the_check_too() {
    // the check does not rely on the reader: the same commit in two spellings must not slip past the "strictly after the source" test
    let mut shouting = row();
    shouting.index_commit = SOURCE.to_uppercase();
    let mut history = History::new();
    history.lines.insert(
        (
            SOURCE.to_uppercase(),
            shouting.name.clone(),
            shouting.version.clone(),
        ),
        SUM.into(),
    );
    let refused = check(&[shouting], &[], &history).unwrap_err();
    assert!(
        refused.values().next().unwrap().contains("shape"),
        "{refused:?}"
    );
    let mut path = row();
    path.name = "../x".into();
    let refused = check(&[path], &[], &History::new()).unwrap_err();
    assert!(
        refused.values().next().unwrap().contains("shape"),
        "{refused:?}"
    );
}
