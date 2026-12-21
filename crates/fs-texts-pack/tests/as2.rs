//! Pattern: none (test). Text objects of AS2 (`*.as2.json`) are read into the same sources as the `.mf2` files and packed the same way.

use std::fs;

use fs_texts_pack::{pack, read_dir, PackError};

const COMMON: &str = r#"{
  "@context": ["https://www.w3.org/ns/activitystreams", { "fs": "https://freesynergy.net/ns#" }],
  "type": "Collection",
  "items": [
    {"type": "fs:Text", "id": "common.ok", "summary": "Confirms a notice", "contentMap": {"en": "OK", "de": "OK"}},
    {"type": "fs:Text", "id": "common.cancel", "summary": "Leaves a dialog without a change", "contentMap": {"en": "Cancel", "de": "Abbrechen"}}
  ]
}"#;

fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    dir
}

fn problems(dir: &std::path::Path) -> Vec<String> {
    match read_dir(dir) {
        Err(PackError::Check(list)) => list,
        other => panic!("expected a check error, got {other:?}"),
    }
}

#[test]
fn text_objects_alone_are_a_source_for_every_language_they_name() {
    let dir = folder(&[("common.as2.json", COMMON)]);
    let sources = read_dir(dir.path()).unwrap();
    let languages: Vec<_> = sources.iter().map(|s| s.language.as_str()).collect();
    assert_eq!(languages, ["de", "en"]);
    assert!(sources[1].text.contains("common.cancel = Cancel"));
    assert!(pack(&sources, &[]).is_ok());
}

#[test]
fn objects_and_mf2_pairs_are_packed_together_and_the_bytes_do_not_depend_on_the_order_of_files() {
    let both = folder(&[
        ("common.as2.json", COMMON),
        ("en.mf2", "greeting = Hello\n"),
        ("de.mf2", "greeting = Hallo\n"),
    ]);
    let sources = read_dir(both.path()).unwrap();
    let packed = pack(&sources, &[]).unwrap();
    assert!(packed.files.keys().any(|n| n.starts_with("manifest")));
    let again = pack(&read_dir(both.path()).unwrap(), &[]).unwrap();
    assert_eq!(packed.files, again.files);
}

#[test]
fn an_id_given_by_a_mf2_file_and_an_object_is_a_problem() {
    let dir = folder(&[
        ("common.as2.json", COMMON),
        ("en.mf2", "common.ok = Okay\n"),
        ("de.mf2", "common.ok = Okay\n"),
    ]);
    let found = problems(dir.path());
    assert!(
        found
            .iter()
            .any(|p| p.contains("common.ok") && p.contains("given twice")),
        "{found:?}"
    );
}

#[test]
fn a_missing_summary_a_wrong_type_a_bad_id_and_a_missing_language_are_named() {
    let bad = r#"{"items": [
      {"type": "fs:Text", "id": "a.one", "contentMap": {"en": "One"}},
      {"type": "Note", "id": "a.two", "summary": "x", "contentMap": {"en": "Two"}},
      {"type": "fs:Text", "id": "a b", "summary": "x", "contentMap": {"en": "Three"}},
      {"type": "fs:Text", "id": "a.four", "summary": "x"},
      {"type": "fs:Text", "id": "a.five", "summary": "x", "contentMap": {"en": ""}}
    ]}"#;
    let dir = folder(&[("bad.as2.json", bad)]);
    let found = problems(dir.path());
    for want in [
        "no `summary`",
        "not `fs:Text`",
        "no identifier",
        "no `contentMap`",
        "has no message",
    ] {
        assert!(found.iter().any(|p| p.contains(want)), "{want}: {found:?}");
    }
}

#[test]
fn a_language_that_one_object_lacks_is_the_pair_check_of_the_packer() {
    let one = r#"{"items": [{"type": "fs:Text", "id": "only.en", "summary": "x", "contentMap": {"en": "Only"}},
                            {"type": "fs:Text", "id": "both", "summary": "x", "contentMap": {"en": "B", "de": "B"}}]}"#;
    let dir = folder(&[("t.as2.json", one)]);
    let sources = read_dir(dir.path()).unwrap();
    match pack(&sources, &[]) {
        Err(PackError::Check(list)) => {
            assert!(list.iter().any(|p| p.contains("only.en")), "{list:?}");
        }
        other => panic!("expected a missing pair, got {other:?}"),
    }
}

#[test]
fn a_file_that_is_no_json_or_no_collection_is_a_problem_not_a_skip() {
    let dir = folder(&[("a.as2.json", "not json"), ("b.as2.json", "{}")]);
    let found = problems(dir.path());
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn a_multi_line_message_keeps_its_lines() {
    let text = r#"{"items": [{"type": "fs:Text", "id": "m.two", "summary": "x", "contentMap": {"en": "one\ntwo", "de": "eins\nzwei"}}]}"#;
    let dir = folder(&[("m.as2.json", text)]);
    let sources = read_dir(dir.path()).unwrap();
    assert!(pack(&sources, &[]).is_ok());
}
