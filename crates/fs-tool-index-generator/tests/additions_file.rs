//! Pattern: Arrange-Act-Assert (the expected-additions file with BOTH kinds: round trip across the kinds, the shape of an attested entry, the keys of
//! each kind, one entry per version across kinds, and the check of attested entries against the import list and the old index at the freeze point).

use fs_tool_index_generator::{
    check_attested, parse_additions_file, render_additions_file, Additions, AttestedRow, ImportRow,
};

mod support_extra;

use support_extra::*;

const TAG_SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const OBJECT_SUM: &str = "aaaa3af0487d6eef3af0487d6eef3af0487d6eef3af0487d6eef3af0487abcd1";

fn attested(name: &str, version: &str) -> AttestedRow {
    AttestedRow {
        name: name.into(),
        version: version.into(),
        sha256: OBJECT_SUM.into(),
        repo: format!("FreeSynergy-Net/{name}"),
        tag: format!("v{version}"),
        sha: TAG_SHA.into(),
    }
}

fn both() -> Additions {
    Additions {
        source: SOURCE.into(),
        freeze: FREEZE.into(),
        old_index: vec![row()],
        attested: vec![attested("fs-core-object", "0.9.0")],
    }
}

fn text() -> String {
    render_additions_file(&both()).unwrap()
}

/// A-1: both kinds in one file round-trip byte-equal and the entries are sorted by crate across the kinds.
#[test]
fn a1_both_kinds_round_trip_and_are_sorted_across_the_kinds() {
    let text = text();
    let parsed = parse_additions_file(&text).unwrap();
    assert_eq!(parsed, both());
    assert_eq!(render_additions_file(&parsed).unwrap(), text);
    let at = text.find("fs-core-object").unwrap();
    let old = text.find("fs-kernel-scene-stage").unwrap();
    assert!(at < old, "the attested entry sorts before: {text}");
    let swapped = text.replacen("fs-core-object", "fs-zzz-object", 1);
    assert!(
        parse_additions_file(&swapped).is_err(),
        "order is part of the file"
    );
}

/// A-2: every field of an attested entry has its shape; a name alone never is enough.
#[test]
fn a2_the_shape_of_an_attested_entry_is_checked_when_read() {
    for (what, from, to) in [
        ("tag not v<version>", "\"v0.9.0\"", "\"v0.9.1\""),
        ("tag a ref", "\"v0.9.0\"", "\"main\""),
        ("sha short", TAG_SHA, "0123"),
        (
            "sha upper",
            TAG_SHA,
            "0123456789ABCDEF0123456789abcdef01234567",
        ),
        (
            "repo without owner",
            "FreeSynergy-Net/fs-core-object",
            "fs-core-object",
        ),
        (
            "repo with a path",
            "FreeSynergy-Net/fs-core-object",
            "A/b/c",
        ),
        ("repo option", "FreeSynergy-Net/fs-core-object", "--x/fs"),
        ("cksum short", OBJECT_SUM, "abcd"),
        ("version a word", "\"0.9.0\"", "\"main\""),
    ] {
        let bad = text().replacen(from, to, 1);
        assert!(
            parse_additions_file(&bad).is_err(),
            "{what} must be refused"
        );
    }
}

/// A-3: a key of the other kind, a missing key and an unknown kind are refused.
#[test]
fn a3_each_kind_has_exactly_its_keys() {
    let t = text();
    assert!(parse_additions_file(&t.replacen("repo = ", "reason = \"x\"\nrepo = ", 1)).is_err());
    assert!(
        parse_additions_file(&t.replacen("sha = ", "index_commit = \"x\"\nsha = ", 1)).is_err()
    );
    assert!(parse_additions_file(&t.replacen("tag = \"v0.9.0\"\n", "", 1)).is_err());
    assert!(parse_additions_file(&t.replacen("\"attested\"", "\"imported\"", 1)).is_err());
    assert!(parse_additions_file(&t.replacen("kind = \"old-index\"\n", "", 1)).is_err());
}

/// A-4: one entry per (crate, version) across both kinds.
#[test]
fn a4_a_version_stands_once_across_the_kinds() {
    let mut twice = both();
    twice.attested[0] = attested("fs-kernel-scene-stage", "0.11.0");
    assert!(
        parse_additions_file(&render_additions_file(&twice).unwrap())
            .unwrap_err()
            .contains("twice")
    );
}

/// A-5: an attested entry is refused when the old index holds the version at the freeze point (`check_attested`), and when it is in the import list.
#[test]
fn a5_an_attested_entry_is_never_a_version_of_the_old_index_or_of_the_import_list() {
    let rows = vec![attested("fs-core-object", "0.9.0")];
    let mut history = History::new();
    assert!(check_attested(&rows, FREEZE, &[], &history).is_ok());
    history.lines.insert(
        (FREEZE.into(), "fs-core-object".into(), "0.9.0".into()),
        OBJECT_SUM.into(),
    );
    let refused = check_attested(&rows, FREEZE, &[], &history).unwrap_err();
    assert!(refused[&("fs-core-object".into(), "0.9.0".into())].contains("already holds"));
    let imports = vec![ImportRow {
        name: "fs-core-object".into(),
        version: "0.9.0".into(),
        sha256: OBJECT_SUM.into(),
    }];
    let refused = check_attested(&rows, FREEZE, &imports, &History::new()).unwrap_err();
    assert!(refused[&("fs-core-object".into(), "0.9.0".into())].contains("import list"));
    let mut broken = History::new();
    broken.broken = true;
    assert!(check_attested(&rows, FREEZE, &[], &broken).is_err());
}

// ---- the attested entry must come from exactly its release ----

use fs_tool_index_generator::{check_attested_origin, Asset, Release, RepoFacts, Report, Row};

fn release_of(row: &AttestedRow) -> Release {
    Release {
        repo: RepoFacts {
            slug: row.repo.clone(),
            id: 1,
            fork: false,
            archived: false,
        },
        tag: row.tag.clone(),
        tag_commit: row.sha.clone(),
        attested_at: 1,
        assets: vec![Asset {
            name: row.name.clone(),
            version: row.version.clone(),
            sha256: row.sha256.clone(),
            attested_at: 1,
            run_uri: "run".into(),
        }],
    }
}

fn report_of(row: &AttestedRow) -> Report {
    let mut report = Report::default();
    report.rows.insert(
        row.name.clone(),
        vec![Row::new(&row.name, &row.version, &row.sha256)],
    );
    report
}

/// A-6: an entry is accepted only when a row was generated AND a release of exactly its repository, tag and commit holds the asset.
#[test]
fn a6_an_attested_entry_must_come_from_exactly_its_release() {
    let entry = attested("fs-core-object", "0.9.0");
    let ok = check_attested_origin(
        std::slice::from_ref(&entry),
        &[release_of(&entry)],
        &report_of(&entry),
    );
    assert!(ok.is_ok());
    let key = ("fs-core-object".to_owned(), "0.9.0".to_owned());
    for (what, change) in [
        ("another repo", 0),
        ("another tag", 1),
        ("another commit", 2),
        ("another asset checksum", 3),
    ] {
        let mut release = release_of(&entry);
        match change {
            0 => release.repo.slug = "FreeSynergy-Net/other".into(),
            1 => release.tag = "v0.9.1".into(),
            2 => release.tag_commit = "f".repeat(40),
            _ => release.assets[0].sha256 = "e".repeat(64),
        }
        let refused =
            check_attested_origin(std::slice::from_ref(&entry), &[release], &report_of(&entry))
                .unwrap_err();
        assert!(refused[&key].contains("exactly"), "{what}");
    }
    let refused = check_attested_origin(
        std::slice::from_ref(&entry),
        &[release_of(&entry)],
        &Report::default(),
    )
    .unwrap_err();
    assert!(refused[&key].contains("no row was generated"));
    let mut other_sum = report_of(&entry);
    other_sum.rows.get_mut("fs-core-object").unwrap()[0].cksum = "e".repeat(64);
    assert!(check_attested_origin(
        std::slice::from_ref(&entry),
        &[release_of(&entry)],
        &other_sum
    )
    .is_err());
    let none = check_attested_origin(&[entry], &[], &Report::default());
    assert!(none.is_err(), "an entry nobody produced is refused");
}
