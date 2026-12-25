//! Pattern: Arrange-Act-Assert (the wave list `data/retired-names-wave.toml` and the ONE loader of both retired lists).

use fs_tool_pointer_text::{parse_wave, RetiredNames};

const TSV: &str = "fs-types\tfs-kernel-types\t0.1.11\nrepo-gates\tfs-kernel-types-repo-gates\t-\n";
const ROW: &str = "[[retired]]\nold = \"fs-a\"\nnew = [\"fs-b\"]\nrepo = \"fs-a\"\npublished = true\ndrop_release = \"open\"\n";

#[test]
fn a_wave_row_is_read_with_every_field() {
    let rows = parse_wave(ROW).expect("parses");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].old, "fs-a");
    assert_eq!(rows[0].new, ["fs-b"]);
    assert!(rows[0].published);
    assert_eq!(rows[0].drop_release, "open");
}

#[test]
fn a_pointer_field_is_refused_there_is_none() {
    let text = format!("{ROW}pointer = \"0.1.0\"\n");
    let e = parse_wave(&text).expect_err("unknown key");
    assert!(e.contains("unknown key `pointer`"), "{e}");
}

#[test]
fn a_missing_key_a_bad_drop_release_and_a_duplicate_old_name_are_refused() {
    let no_repo = ROW.replace("repo = \"fs-a\"\n", "");
    assert!(parse_wave(&no_repo)
        .expect_err("no repo")
        .contains("`repo`"));
    let bad = ROW.replace("\"open\"", "\"0.24.0\"");
    assert!(parse_wave(&bad)
        .expect_err("bad drop")
        .contains("drop_release"));
    let twice = format!("{ROW}{ROW}");
    assert!(parse_wave(&twice)
        .expect_err("twice")
        .contains("listed twice"));
    let empty_new = ROW.replace("[\"fs-b\"]", "[]");
    assert!(parse_wave(&empty_new)
        .expect_err("empty new")
        .contains("`new`"));
}

#[test]
fn a_drop_release_of_repo_at_version_is_accepted() {
    let text = ROW.replace("\"open\"", "\"fs-kernel-forms@0.24.0\"");
    assert_eq!(
        parse_wave(&text).expect("ok")[0].drop_release,
        "fs-kernel-forms@0.24.0"
    );
}

#[test]
fn the_loader_reads_both_files_and_joins_a_split() {
    let wave = ROW
        .replace("[\"fs-b\"]", "[\"fs-b\", \"fs-c\"]")
        .replace("\"open\"", "\"fs-a@1.0.0\"");
    let rows = RetiredNames::parse_with_wave(TSV, &wave)
        .expect("loads")
        .into_rows();
    assert_eq!(
        rows.get("fs-types").map(String::as_str),
        Some("fs-kernel-types")
    );
    assert_eq!(rows.get("fs-a").map(String::as_str), Some("fs-b + fs-c"));
}

#[test]
fn an_old_name_in_both_files_is_red() {
    let wave = ROW.replace("fs-a\"\nnew", "fs-types\"\nnew");
    let e = RetiredNames::parse_with_wave(TSV, &wave).expect_err("both");
    assert!(
        e.contains("`fs-types` is in") || e.contains("fs-types"),
        "{e}"
    );
}

#[test]
fn a_new_name_that_is_an_old_name_is_red_in_either_direction() {
    let reuse_wave = ROW.replace("[\"fs-b\"]", "[\"fs-types\"]");
    let e = RetiredNames::parse_with_wave(TSV, &reuse_wave).expect_err("reuse of a tsv old name");
    assert!(e.contains("never reused"), "{e}");
    let two = format!("{ROW}[[retired]]\nold = \"fs-b\"\nnew = [\"fs-z\"]\nrepo = \"fs-b\"\npublished = false\ndrop_release = \"open\"\n");
    let e = RetiredNames::parse_with_wave(TSV, &two).expect_err("chain");
    assert!(e.contains("never reused"), "{e}");
}

#[test]
fn the_real_files_load_together_and_published_agrees_with_the_snapshot() {
    let tsv = include_str!("../../../data/retired-crate-names.tsv");
    let wave = include_str!("../../../data/retired-names-wave.toml");
    RetiredNames::parse_with_wave(tsv, wave).expect("the real files load together");
    let snapshot = include_str!("../../../data/crates-index-snapshot.tsv");
    let listed: std::collections::BTreeSet<&str> = snapshot
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').next())
        .collect();
    for row in parse_wave(wave).expect("rows") {
        if listed.contains(row.old.as_str()) {
            assert!(
                row.published,
                "{} is in the index snapshot but published = false",
                row.old
            );
        }
    }
}

#[test]
fn an_open_row_blocks_reuse_but_is_not_due_and_a_row_with_a_release_is_due() {
    let open = RetiredNames::parse_with_wave(TSV, ROW).expect("loads");
    assert!(!open.contains("fs-a"), "an open row is not due");
    assert!(open.open_names().contains("fs-a"));
    assert!(open.contains("fs-types"), "the generated rows stay due");
    let due = RetiredNames::parse_with_wave(TSV, &ROW.replace("\"open\"", "\"fs-a@1.0.0\""))
        .expect("loads");
    assert!(due.contains("fs-a"));
    assert!(due.open_names().is_empty());
    // the never-reuse check still sees an open row: a new name that is its old name is red
    let reuse = format!("{ROW}[[retired]]\nold = \"fs-x\"\nnew = [\"fs-a\"]\nrepo = \"fs-x\"\npublished = false\ndrop_release = \"open\"\n");
    assert!(RetiredNames::parse_with_wave(TSV, &reuse)
        .expect_err("reuse")
        .contains("never reused"));
}
