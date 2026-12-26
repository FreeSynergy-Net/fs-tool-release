//! Pattern: Arrange-Act-Assert (the extra import list: named rows next to the import list, each one proven against the old index at its own commit).

use std::collections::BTreeMap;

use fs_tool_index_generator::{
    check_extra, parse_extra_file, render_extra_file, ExtraRow, ImportRow, OldIndexHistory,
};

const SOURCE: &str = "247e9fac1111111111111111111111111111111a";
const MIDDLE: &str = "1336b9f51111111111111111111111111111111b";
const FREEZE: &str = "4c7064c61111111111111111111111111111111c";
const EARLIER: &str = "0a1b2c3d1111111111111111111111111111111d";
const LATER: &str = "5e5e5e5e1111111111111111111111111111111e";
const OUTSIDE: &str = "9999999911111111111111111111111111111111";
const SUM: &str = "d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487abcd";

/// The old index history of a test: lines by commit, and the order of the commits (oldest first).
struct History {
    lines: BTreeMap<(String, String, String), String>,
    order: Vec<&'static str>,
    broken: bool,
}

impl History {
    fn new() -> Self {
        let mut lines = BTreeMap::new();
        lines.insert(
            (
                MIDDLE.to_owned(),
                "fs-kernel-scene-stage".to_owned(),
                "0.11.0".to_owned(),
            ),
            SUM.to_owned(),
        );
        Self {
            lines,
            order: vec![EARLIER, SOURCE, MIDDLE, FREEZE, LATER],
            broken: false,
        }
    }
}

impl OldIndexHistory for History {
    fn cksum_at(&self, commit: &str, name: &str, version: &str) -> Result<Option<String>, String> {
        if self.broken {
            return Err("the old index could not be read".into());
        }
        Ok(self
            .lines
            .get(&(commit.to_owned(), name.to_owned(), version.to_owned()))
            .cloned())
    }

    fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool, String> {
        if self.broken {
            return Err("the old index could not be read".into());
        }
        let place = |c: &str| self.order.iter().position(|o| *o == c);
        match (place(ancestor), place(descendant)) {
            (Some(a), Some(d)) => Ok(a <= d),
            _ => Ok(false),
        }
    }
}

fn row() -> ExtraRow {
    ExtraRow {
        name: "fs-kernel-scene-stage".into(),
        version: "0.11.0".into(),
        sha256: SUM.into(),
        index_commit: MIDDLE.into(),
        reason: "old kernel line, not attested".into(),
    }
}

fn check(
    rows: &[ExtraRow],
    imports: &[ImportRow],
    history: &History,
) -> Result<Vec<ImportRow>, BTreeMap<(String, String), String>> {
    check_extra(rows, SOURCE, FREEZE, imports, history)
}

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
fn e9_the_file_round_trips_byte_equal_and_is_sorted() {
    let mut second = row();
    second.name = "fs-aaa".into();
    let text = render_extra_file(SOURCE, FREEZE, &[row(), second.clone()]).unwrap();
    assert!(
        text.starts_with(&format!(
            "# source: fs-crates commit {SOURCE}\n# freeze: fs-crates commit {FREEZE}\n"
        )),
        "{text}"
    );
    let (source, freeze, rows) = parse_extra_file(&text).unwrap();
    assert_eq!((source.as_str(), freeze.as_str()), (SOURCE, FREEZE));
    assert_eq!(rows[0], second, "sorted by name and version");
    assert_eq!(render_extra_file(&source, &freeze, &rows).unwrap(), text);
}

#[test]
fn e10_a_file_that_is_not_sorted_or_has_no_headers_or_misses_a_field_is_refused() {
    let text = render_extra_file(SOURCE, FREEZE, &[row()]).unwrap();
    assert!(parse_extra_file(&text.replace("# freeze", "# frozen")).is_err());
    assert!(parse_extra_file(&text.replace("reason = ", "why = ")).is_err());
    let mut second = row();
    second.name = "fs-aaa".into();
    let both = render_extra_file(SOURCE, FREEZE, &[row(), second]).unwrap();
    // swap the two entries by hand: the order is part of the file
    let (head, rest) = both.split_once("[[extra]]").unwrap();
    let parts: Vec<&str> = rest.split("[[extra]]").collect();
    let swapped = format!("{head}[[extra]]{}[[extra]]{}", parts[1], parts[0]);
    assert!(parse_extra_file(&swapped).is_err());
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

fn rendered_with(change: impl Fn(&str) -> String) -> String {
    change(&render_extra_file(SOURCE, FREEZE, &[row()]).unwrap())
}

#[test]
fn e12_every_field_of_a_row_is_checked_in_its_shape_when_the_file_is_read() {
    let upper = MIDDLE.to_uppercase();
    for (what, bad) in [
        (
            "index_commit uppercase",
            rendered_with(|t| t.replace(MIDDLE, &upper)),
        ),
        (
            "index_commit short",
            rendered_with(|t| t.replace(MIDDLE, "1336b9f5")),
        ),
        (
            "index_commit an option",
            rendered_with(|t| t.replace(MIDDLE, "--output=x")),
        ),
        (
            "index_commit a ref name",
            rendered_with(|t| t.replace(MIDDLE, "main")),
        ),
        ("sha256 short", rendered_with(|t| t.replace(SUM, "abcd"))),
        (
            "sha256 uppercase",
            rendered_with(|t| t.replace(SUM, &SUM.to_uppercase())),
        ),
        (
            "name a path",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"../x\"")),
        ),
        (
            "name with a slash",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"a/b\"")),
        ),
        (
            "name dot-leading",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\".x\"")),
        ),
        (
            "name an option",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"--x\"")),
        ),
        (
            "name uppercase",
            rendered_with(|t| t.replace("\"fs-kernel-scene-stage\"", "\"Fs-X\"")),
        ),
        (
            "version a path",
            rendered_with(|t| t.replace("\"0.11.0\"", "\"1.0.0/../x\"")),
        ),
        (
            "version a word",
            rendered_with(|t| t.replace("\"0.11.0\"", "\"main\"")),
        ),
        (
            "reason empty",
            rendered_with(|t| t.replace("\"old kernel line, not attested\"", "\"\"")),
        ),
        (
            "source header uppercase",
            rendered_with(|t| t.replacen(SOURCE, &SOURCE.to_uppercase(), 1)),
        ),
        (
            "freeze header uppercase",
            rendered_with(|t| t.replacen(FREEZE, &FREEZE.to_uppercase(), 1)),
        ),
    ] {
        assert!(
            parse_extra_file(&bad).is_err(),
            "{what} must be refused when read"
        );
    }
    assert!(parse_extra_file(&rendered_with(str::to_owned)).is_ok());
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
