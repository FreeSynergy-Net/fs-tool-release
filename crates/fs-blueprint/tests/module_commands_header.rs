//! Pattern: Arrange-Act-Assert (the header of a module sheet: `format = "fsp/1"` and `role = "module"` are what the kit reader of the sheet requires; the
//! commands gate reads the same sheet, so it accepts exactly these two words, optional, and the published catalog never carries them).

use fs_blueprint::module_commands::emit;

const BODY: &str = r#"
module = "note"
contract = "note"
contract_version = "0.2.0"

[[commands]]
capability = "note.create"
object = "Note"
activity = "Create"
"#;

fn with(header: &str) -> String {
    format!("{header}{BODY}")
}

#[test]
fn h_01_the_header_of_the_kit_reader_is_accepted_and_not_written_to_the_catalog() {
    let out = emit(&with("format = \"fsp/1\"\nrole = \"module\"\n"), "0.1.0").unwrap();
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(
        json.get("format").is_none() && json.get("role").is_none(),
        "{out}"
    );
    assert_eq!(json["commands"][0]["capability"], "note.create");
}

#[test]
fn h_02_a_sheet_without_the_header_and_one_with_only_one_key_stay_accepted() {
    for header in ["", "format = \"fsp/1\"\n", "role = \"module\"\n"] {
        assert!(emit(&with(header), "0.1.0").is_ok(), "{header:?}");
    }
}

#[test]
fn h_03_any_other_word_of_the_header_is_refused_and_names_the_allowed_word() {
    let bad_format = emit(&with("format = \"fsp/2\"\n"), "0.1.0").unwrap_err();
    assert!(
        bad_format.contains("`format`") && bad_format.contains("fsp/1"),
        "{bad_format}"
    );
    let bad_role = emit(&with("role = \"program\"\n"), "0.1.0").unwrap_err();
    assert!(
        bad_role.contains("`role`") && bad_role.contains("module"),
        "{bad_role}"
    );
    let wrong_type = emit(&with("role = 3\n"), "0.1.0").unwrap_err();
    assert!(wrong_type.contains("`role`"), "{wrong_type}");
}
