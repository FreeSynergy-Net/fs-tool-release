//! Pattern: Arrange-Act-Assert (the field key `computed` of the module sheet: the host fills the field from the caller's actor).

use fs_blueprint::module_commands::emit;
use serde_json::{json, Value};

const SHEET: &str = r#"
module = "decisions"
contract = "decisions@1.0.0"
contract_version = "1.0.0"

[[commands]]
capability = "decisions.review"
object = "review-row"
activity = "Create"

[[kinds]]
kind = "review-row"
object = "ReviewRow"
sets = [{ set = "records", version = 1 }]

[[kinds.field]]
name = "verdict"
basic = "text"
label = "decisions.field.verdict"

[[kinds.field]]
name = "advisor"
basic = "reference"
target = "Actor"
label = "decisions.field.advisor"
read_only = true
computed = "actor"
"#;

fn json_of(text: &str) -> Value {
    serde_json::from_str(&emit(text, "0.0.1").expect("emits")).expect("json")
}

#[test]
fn a_computed_field_reaches_commands_json_beside_stamped() {
    let out = json_of(SHEET);
    assert_eq!(out["kinds"][0]["computed"], json!({ "advisor": "actor" }));
}

#[test]
fn a_text_field_may_be_computed_too() {
    let text = SHEET.replace(
        "basic = \"reference\"\ntarget = \"Actor\"",
        "basic = \"text\"",
    );
    assert_eq!(
        json_of(&text)["kinds"][0]["computed"],
        json!({ "advisor": "actor" })
    );
}

#[test]
fn a_kind_without_computed_fields_has_no_computed_object() {
    let plain = SHEET.replace("computed = \"actor\"\n", "");
    assert!(json_of(&plain)["kinds"][0].get("computed").is_none());
}

#[test]
fn a_word_outside_the_closed_set_is_refused() {
    for word in ["\"person\"", "true", "\"\""] {
        let broken = SHEET.replace("computed = \"actor\"", &format!("computed = {word}"));
        let err = emit(&broken, "0.0.1").expect_err("refused");
        assert!(
            err.contains("computed"),
            "refused for another reason: {err}"
        );
    }
}

#[test]
fn a_computed_field_that_is_not_read_only_single_reference_or_text_is_refused() {
    for (broken, needle) in [
        (SHEET.replace("read_only = true\n", ""), "read_only"),
        (
            SHEET.replace(
                "computed = \"actor\"",
                "multiple = true\ncomputed = \"actor\"",
            ),
            "multiple",
        ),
        (
            SHEET.replace(
                "basic = \"reference\"\ntarget = \"Actor\"",
                "basic = \"integer\"",
            ),
            "integer",
        ),
    ] {
        let err = emit(&broken, "0.0.1").expect_err("refused");
        assert!(
            err.contains("computed") && err.contains(needle),
            "refused for another reason: {err}"
        );
    }
}

#[test]
fn a_field_that_is_computed_and_stamped_is_refused() {
    let both = SHEET.replace(
        "computed = \"actor\"",
        "computed = \"actor\"\nstamped = \"initiator\"",
    );
    let err = emit(&both, "0.0.1").expect_err("refused");
    assert!(err.contains("computed") && err.contains("stamped"), "{err}");
}
