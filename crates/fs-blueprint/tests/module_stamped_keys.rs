//! Pattern: Arrange-Act-Assert (the field key `stamped` and the kind key `append_only` of the module sheet, for the host's record-create port).

use fs_blueprint::module_commands::emit;
use serde_json::{json, Value};

const SHEET: &str = r#"
module = "workflow"
contract = "workflow@1.0.0"
contract_version = "1.0.0"

[[commands]]
capability = "workflow.add"
object = "run-steps"
activity = "Create"

[[kinds]]
kind = "run-steps"
object = "RunStep"
append_only = true
sets = [{ set = "records", version = 1 }]

[[kinds.field]]
name = "run"
basic = "reference"
target = "Run"
label = "workflow.field.run"

[[kinds.field]]
name = "startedAt"
basic = "dateTime"
label = "workflow.field.started-at"
stamped = "now"

[[kinds.field]]
name = "by"
basic = "reference"
target = "Profile"
label = "workflow.field.by"
stamped = "initiator"

[[kinds.field]]
name = "position"
basic = "integer"
label = "workflow.field.position"
stamped = { sequence = { within = "run" } }
"#;

fn json_of(text: &str) -> Value {
    serde_json::from_str(&emit(text, "0.0.1").expect("emits")).expect("json")
}

#[test]
fn stamped_fields_and_append_only_reach_commands_json() {
    let out = json_of(SHEET);
    assert_eq!(out["kinds"][0]["append_only"], json!(true));
    assert_eq!(
        out["kinds"][0]["stamped"],
        json!({
            "startedAt": "now",
            "by": "initiator",
            "position": { "sequence": { "within": "run" } }
        })
    );
}

#[test]
fn a_kind_without_stamps_has_no_stamped_object() {
    let plain = SHEET
        .replace("stamped = \"now\"\n", "")
        .replace("stamped = \"initiator\"\n", "")
        .replace("stamped = { sequence = { within = \"run\" } }\n", "");
    let out = json_of(&plain);
    assert!(out["kinds"][0].get("stamped").is_none());
}

#[test]
fn a_wrong_stamp_or_append_only_value_is_refused() {
    for broken in [
        SHEET.replace("append_only = true", "append_only = \"yes\""),
        SHEET.replace("stamped = \"now\"", "stamped = \"later\""),
        SHEET.replace("stamped = \"now\"", "stamped = true"),
        // `now` on a field kind that cannot be stamped with a time
        SHEET.replace(
            "name = \"startedAt\"\nbasic = \"dateTime\"",
            "name = \"startedAt\"\nbasic = \"integer\"",
        ),
        // `initiator` on an integer
        SHEET.replace(
            "name = \"by\"\nbasic = \"reference\"\ntarget = \"Profile\"",
            "name = \"by\"\nbasic = \"integer\"",
        ),
        // `sequence` on a text field
        SHEET.replace(
            "name = \"position\"\nbasic = \"integer\"",
            "name = \"position\"\nbasic = \"text\"",
        ),
        // `sequence` naming a field that is no reference
        SHEET.replace("within = \"run\"", "within = \"startedAt\""),
        // `sequence` naming a field that does not exist
        SHEET.replace("within = \"run\"", "within = \"nowhere\""),
        // a stamp table with an unknown word
        SHEET.replace(
            "{ sequence = { within = \"run\" } }",
            "{ sequence = { within = \"run\", step = 2 } }",
        ),
        SHEET.replace(
            "{ sequence = { within = \"run\" } }",
            "{ counter = { within = \"run\" } }",
        ),
    ] {
        let err = emit(&broken, "0.0.1").expect_err("refused");
        assert!(
            ["stamped", "append_only", "sequence"]
                .iter()
                .any(|w| err.contains(w)),
            "refused for another reason: {err}"
        );
    }
}

#[test]
fn a_multiple_stamped_field_is_refused() {
    let multiple = SHEET.replace("stamped = \"now\"", "multiple = true\nstamped = \"now\"");
    assert!(emit(&multiple, "0.0.1")
        .expect_err("refused")
        .contains("stamped"));
}

#[test]
fn an_append_only_kind_with_an_update_or_delete_command_is_refused() {
    for activity in ["Update", "Delete"] {
        let sheet = SHEET.replace(
            "[[kinds]]",
            &format!(
                "[[commands]]\ncapability = \"workflow.change\"\nobject = \"run-steps\"\nactivity = \"{activity}\"\n\n[[kinds]]"
            ),
        );
        let err = emit(&sheet, "0.0.1").expect_err("refused");
        assert!(
            err.contains("append_only") && err.contains("workflow.change"),
            "{err}"
        );
    }
    // without append_only the same command is fine
    let open = SHEET.replace("append_only = true\n", "").replace(
        "[[kinds]]",
        "[[commands]]\ncapability = \"workflow.change\"\nobject = \"run-steps\"\nactivity = \"Update\"\n\n[[kinds]]",
    );
    assert!(emit(&open, "0.0.1").is_ok());
}

#[test]
fn a_stamped_field_without_name_or_basic_is_refused_by_the_general_field_check() {
    for broken in [
        SHEET.replace("name = \"startedAt\"\n", ""),
        SHEET.replace("basic = \"dateTime\"\n", ""),
    ] {
        let err = emit(&broken, "0.0.1").expect_err("refused");
        assert!(err.contains("missing"), "{err}");
    }
}
