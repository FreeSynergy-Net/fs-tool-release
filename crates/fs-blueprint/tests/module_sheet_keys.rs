//! Pattern: Arrange-Act-Assert (the sheet keys of the object layer, step 1: `rights`, a field flag `owned`, and the rules of a kind).

use fs_blueprint::module_commands::emit;
use serde_json::Value;

const SHEET: &str = r#"
module = "workflow"
contract = "workflow@1.0.0"
contract_version = "1.0.0"
rights = "owner-only"

[[commands]]
capability = "workflow.scale"
object = "workflows"
activity = "Update"

[[kinds]]
kind = "workflows"
object = "Workflow"
sets = [{ set = "records", version = 1 }]

[[kinds.field]]
name = "title"
basic = "text"
label = "workflow.field.title"

[[kinds.field]]
name = "steps"
basic = "reference"
target = "Step"
multiple = true
owned = true
label = "workflow.field.steps"

[[kinds.rules]]
word = "delete"
says = "workflow.rule.locked"
spec = { kind = "not", "1.kind" = "record.is-anchor" }
"#;

fn json(text: &str) -> Value {
    serde_json::from_str(&emit(text, "0.0.1").expect("emits")).expect("json")
}

#[test]
fn rights_owned_and_rules_reach_commands_json() {
    let out = json(SHEET);
    assert_eq!(out["rights"], "owner-only");
    assert_eq!(out["kinds"][0]["owned"], serde_json::json!(["steps"]));
    assert_eq!(out["kinds"][0]["rules"][0]["word"], "delete");
    assert_eq!(
        out["kinds"][0]["rules"][0]["spec"]["1.kind"],
        "record.is-anchor"
    );
}

#[test]
fn a_rule_without_says_or_with_an_unknown_key_is_refused() {
    for broken in [
        SHEET.replace("says = \"workflow.rule.locked\"\n", ""),
        SHEET.replace("word = \"delete\"", "word = \"delete\"\nwhy = \"x\""),
    ] {
        assert!(emit(&broken, "0.0.1").is_err());
    }
}
