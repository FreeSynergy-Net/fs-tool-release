//! Pattern: none (test). Folding the `[[message]]` rows of a form file into `[[text]]` rows.

use fs_texts_pack::{fold_form, Common, PackError};

fn common() -> Common {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("common.as2.json");
    std::fs::write(
        &path,
        r#"{"items": [
          {"type": "fs:Text", "id": "common.cancel", "summary": "x", "contentMap": {"en": "Cancel", "de": "Abbrechen"}},
          {"type": "fs:Text", "id": "common.new", "summary": "x", "contentMap": {"en": "New", "de": "Neu"}}
        ]}"#,
    )
    .unwrap();
    Common::read(&path).unwrap()
}

const FORM: &str = r#"# the form
id = "calendar"

[[message]]
elem = "message:cal-cancel/de"
key = "cal-cancel"
lang = "de"
text = "Abbrechen"

[[message]]
elem = "message:cal-cancel/en"
key = "cal-cancel"
lang = "en"
text = "Cancel"

[[message]]
elem = "message:cal-new/de"
key = "cal-new"
lang = "de"
text = "Neuer Termin"

[[message]]
elem = "message:cal-new/en"
key = "cal-new"
lang = "en"
text = "New"

[[message]]
elem = "message:cal-event/en"
key = "cal-event"
lang = "en"
text = "Event"

[[message]]
elem = "message:cal-event/de"
key = "cal-event"
lang = "de"
text = "Termin"
"#;

#[test]
fn equal_in_every_language_is_a_common_reference_alone() {
    let out = fold_form(FORM, &common()).unwrap();
    assert!(out.toml.contains("key = \"cal-cancel\""));
    assert!(out.toml.contains("common = \"common.cancel\""));
    assert_eq!((out.rows, out.exact, out.partial), (3, 1, 1));
}

#[test]
fn equal_in_some_languages_is_common_plus_the_rest_plus_a_todo_reason() {
    let out = fold_form(FORM, &common()).unwrap();
    assert!(out.toml.contains("common = \"common.new\""));
    assert!(out.toml.contains("map = { de = \"Neuer Termin\" }"));
    assert!(out.toml.contains("reason = \"TODO\""));
}

#[test]
fn a_text_of_its_own_keeps_its_languages_in_a_map() {
    let out = fold_form(FORM, &common()).unwrap();
    assert!(
        out.toml
            .contains("map = { de = \"Termin\", en = \"Event\" }"),
        "{}",
        out.toml
    );
    assert!(!out.toml.contains("[[message]]"));
}

#[test]
fn the_rest_of_the_file_and_its_comments_stay() {
    let out = fold_form(FORM, &common()).unwrap();
    assert!(out.toml.starts_with("# the form\nid = \"calendar\"\n"));
}

#[test]
fn folding_twice_changes_nothing_more() {
    let once = fold_form(FORM, &common()).unwrap();
    let twice = fold_form(&once.toml, &common()).unwrap();
    assert_eq!(twice.toml, once.toml);
    assert_eq!(twice.rows, 0);
}

#[test]
fn a_language_given_twice_or_a_row_without_text_is_refused() {
    let twice = format!(
        "{FORM}\n[[message]]\nelem = \"m\"\nkey = \"cal-new\"\nlang = \"en\"\ntext = \"Again\"\n"
    );
    assert!(matches!(
        fold_form(&twice, &common()),
        Err(PackError::Check(_))
    ));
    let lacking = "[[message]]\nkey = \"a\"\nlang = \"en\"\n";
    assert!(matches!(
        fold_form(lacking, &common()),
        Err(PackError::Check(_))
    ));
}
