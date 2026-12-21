//! Pattern: none (test). Folding `.mf2` pairs into AS2 text objects loses nothing: the folded file packs to the very same bytes.

mod support;

use std::fs;

use fs_texts_pack::{fold, pack, read_dir, Common, PackError, Source};

fn nothing_shared() -> Common {
    Common::default()
}

#[test]
fn the_folded_file_packs_to_the_same_bytes_as_the_pairs() {
    let sources = support::data();
    let folded = fold(&sources, &nothing_shared()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("module.as2.json"), &folded.json).unwrap();
    let again = read_dir(dir.path()).unwrap();
    assert_eq!(
        pack(&sources, &[]).unwrap().files,
        pack(&again, &[]).unwrap().files
    );
}

#[test]
fn the_objects_are_sorted_by_id_and_carry_the_placeholder_meaning() {
    let folded = fold(&support::data(), &nothing_shared()).unwrap();
    let ids: Vec<&str> = folded
        .json
        .lines()
        .filter_map(|l| l.split("\"id\": \"").nth(1))
        .filter_map(|r| r.split('"').next())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted);
    assert!(ids.len() > 1);
    assert!(folded.json.contains("TODO: say what this text means"));
}

#[test]
fn a_text_that_equals_a_shared_one_in_every_language_is_reported_not_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let common = dir.path().join("common.as2.json");
    fs::write(
        &common,
        r#"{"items": [{"type": "fs:Text", "id": "common.ok", "summary": "x", "contentMap": {"en": "OK", "de": "OK"}}]}"#,
    )
    .unwrap();
    let sources = vec![
        Source {
            language: "de".into(),
            text: "dialog-ok = OK\nother = Anders\n".into(),
        },
        Source {
            language: "en".into(),
            text: "dialog-ok = OK\nother = Other\n".into(),
        },
    ];
    let folded = fold(&sources, &Common::read(&common).unwrap()).unwrap();
    assert_eq!(
        folded.same_as_common,
        [("dialog-ok".to_owned(), "common.ok".to_owned())]
    );
    assert!(folded.json.contains("\"dialog-ok\""));
}

#[test]
fn sources_that_are_not_sound_are_not_folded() {
    let sources = vec![
        Source {
            language: "de".into(),
            text: "a = Eins\n".into(),
        },
        Source {
            language: "en".into(),
            text: "a = One\nb = Two\n".into(),
        },
    ];
    match fold(&sources, &nothing_shared()) {
        Err(PackError::Check(list)) => assert!(list.iter().any(|p| p.contains('b')), "{list:?}"),
        other => panic!("expected a check error, got {other:?}"),
    }
}

#[test]
fn a_multi_line_message_survives_the_fold() {
    let sources = vec![
        Source {
            language: "de".into(),
            text: "m =\n  eins\n  zwei\n".into(),
        },
        Source {
            language: "en".into(),
            text: "m =\n  one\n  two\n".into(),
        },
    ];
    let folded = fold(&sources, &nothing_shared()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("m.as2.json"), &folded.json).unwrap();
    let again = read_dir(dir.path()).unwrap();
    assert_eq!(
        pack(&sources, &[]).unwrap().files,
        pack(&again, &[]).unwrap().files
    );
}
