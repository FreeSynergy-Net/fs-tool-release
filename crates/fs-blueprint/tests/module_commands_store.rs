//! A kind without a table of its own: `store = "none"` and `served_by = "<host read word>"` are words of a `[[kinds]]` row that reach the host as
//! written (the kit reader `fs-format-fsp` has them since d1455ed8; the sheet gate of a module such as fs-module-activities must not refuse them).

use fs_blueprint::module_commands::emit;

const TOML: &str = r#"
module = "feed"
contract = "feed"
contract_version = "0.1.0"

[[kinds]]
kind = "entry"
object = "Entry"
names = "at"
store = "none"
served_by = "person_feed"
sets = [{ set = "records.read", version = 1 }]
"#;

#[test]
fn a_kind_without_a_table_keeps_store_and_served_by() {
    let out = emit(TOML, "1.0.0").expect("the sheet is accepted");
    let json: serde_json::Value = serde_json::from_str(&out).expect("JSON");
    assert_eq!(json["kinds"][0]["store"], "none");
    assert_eq!(json["kinds"][0]["served_by"], "person_feed");
}

#[test]
fn store_and_served_by_are_words_not_numbers_or_empty() {
    for (from, to) in [
        ("store = \"none\"", "store = 1"),
        ("served_by = \"person_feed\"", "served_by = \"\""),
    ] {
        let wrong = TOML.replace(from, to);
        assert!(emit(&wrong, "1.0.0").is_err(), "{to}");
    }
}
