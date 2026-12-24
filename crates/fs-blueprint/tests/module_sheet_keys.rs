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

const MEASURE: &str = r#"
module = "recipe"
contract = "recipe@1.0.0"
contract_version = "1.0.0"

[[commands]]
capability = "recipe.scale"
object = "recipes"
activity = "Update"

[[kinds]]
kind = "recipes"
object = "Recipe"

[[kinds.field]]
name = "recipeYield"
basic = "measure"
dimension = "number"
label = "recipe.recipe-yield"
"#;

#[test]
fn the_dimension_of_a_measure_reaches_commands_json() {
    let out = json(MEASURE);
    assert_eq!(out["kinds"][0]["fields"][0]["dimension"], "number");
}

#[test]
fn a_dimension_on_another_basic_type_or_a_bad_name_is_refused() {
    for broken in [
        MEASURE.replace("basic = \"measure\"", "basic = \"text\""),
        MEASURE.replace("dimension = \"number\"", "dimension = \"Not A Name\""),
    ] {
        assert!(emit(&broken, "0.0.1").is_err());
    }
}

fn with_old_keys(rows: &str) -> String {
    SHEET.replace(
        "sets = [{ set = \"records\", version = 1 }]",
        &format!("sets = [{{ set = \"records\", version = 1 }}]\nold_keys = [{rows}]"),
    )
}

#[test]
fn old_keys_reach_commands_json_and_a_key_listed_twice_is_refused() {
    let one = with_old_keys("{ word = \"create\", key = \"workflow.old.create\" }");
    let out = json(&one);
    assert_eq!(out["kinds"][0]["old_keys"][0]["word"], "create");
    assert_eq!(out["kinds"][0]["old_keys"][0]["key"], "workflow.old.create");
    let twice = with_old_keys(
        "{ word = \"create\", key = \"workflow.old.create\" }, { word = \"update\", key = \"workflow.old.create\" }",
    );
    assert!(emit(&twice, "0.0.1").is_err());
    let unknown = with_old_keys("{ word = \"create\", key = \"a.b\", deprecated = true }");
    assert!(emit(&unknown, "0.0.1").is_err());
}

#[test]
fn owned_on_a_field_that_is_no_reference_is_refused() {
    let broken = SHEET.replace(
        "name = \"title\"\nbasic = \"text\"",
        "name = \"title\"\nbasic = \"text\"\nowned = true",
    );
    let error = emit(&broken, "0.0.1").expect_err("refused");
    assert!(
        error.contains("title") && error.contains("reference"),
        "{error}"
    );
}

#[test]
fn an_owned_field_of_a_parent_of_the_sheet_is_owned_by_the_child() {
    let child = format!(
        "{SHEET}\n[[kinds]]\nkind = \"drafts\"\nobject = \"Draft\"\nextends = [\"Workflow\"]\n"
    );
    let out = json(&child);
    assert_eq!(out["kinds"][1]["owned"], serde_json::json!(["steps"]));
}

fn with_words(rows: &str) -> String {
    SHEET.replace(
        "sets = [{ set = \"records\", version = 1 }]",
        &format!("sets = [{{ set = \"records\", version = 1 }}]\nwords = [{rows}]"),
    )
}

#[test]
fn word_facts_reach_commands_json() {
    let out = json(&with_words(
        "{ word = \"delete\", human_only = true, expect = \"required\", ask = \"person.ask.delete\" }",
    ));
    let fact = &out["kinds"][0]["words"][0];
    assert_eq!(fact["word"], "delete");
    assert_eq!(fact["human_only"], true);
    assert_eq!(fact["expect"], "required");
    assert_eq!(fact["ask"], "person.ask.delete");
}

#[test]
fn a_fact_that_would_weaken_a_word_or_is_listed_twice_is_refused() {
    for broken in [
        with_words("{ word = \"delete\", human_only = false }"),
        with_words("{ word = \"delete\", expect = \"optional\" }"),
        with_words(
            "{ word = \"delete\", human_only = true }, { word = \"delete\", human_only = true }",
        ),
        with_words("{ human_only = true }"),
        with_words("{ word = \"delet\", human_only = true }"),
        with_words("{ word = \"delete\", unknown = true }"),
    ] {
        assert!(emit(&broken, "0.0.1").is_err(), "{broken}");
    }
}

#[test]
fn ai_access_defaults_to_no_and_takes_only_no_read_write() {
    let kind = |extra: &str| {
        format!("module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = []\n\n[[kinds]]\nkind = \"notes\"\nobject = \"Note\"\nsets = [{{ set = \"records\", version = 1 }}]\n{extra}")
    };
    assert_eq!(json(&kind(""))["kinds"][0]["ai_access"], "no");
    for v in ["no", "read", "write"] {
        let out = json(&kind(&format!("ai_access = \"{v}\"\n")));
        assert_eq!(out["kinds"][0]["ai_access"], v);
    }
    for bad in ["\"yes\"", "\"\"", "true", "\"Read\""] {
        assert!(
            emit(&kind(&format!("ai_access = {bad}\n")), "0.0.1").is_err(),
            "{bad}"
        );
    }
}

#[test]
fn sees_passes_as_written_one_source_or_a_list_and_a_bad_shape_is_refused() {
    let kind = |extra: &str| {
        format!("module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = []\n\n[[kinds]]\nkind = \"notes\"\nobject = \"Note\"\nsets = [{{ set = \"records\", version = 1 }}]\n{extra}")
    };
    let one = json(&kind("sees = { owner = true }\n"));
    assert_eq!(one["kinds"][0]["sees"]["owner"], true);
    let list = json(&kind(
        "sees = [{ shipped = true }, { by = \"self\", who = \"author\" }]\n",
    ));
    assert_eq!(list["kinds"][0]["sees"][1]["by"], "self");
    let stay = json(&kind("sees = { by = \"member\", of = \"conversation\", on = \"context\", who = \"person\", at = \"created\", from = \"since\", until = \"till\", unless = \"left\" }\n"));
    assert_eq!(stay["kinds"][0]["sees"]["on"], "context");
    for bad in [
        "sees = { owner = \"a\", via = \"b\" }",
        "sees = { of = \"x\" }",
        "sees = { owner = \"a\", of = \"x\" }",
        "sees = []",
        "sees = { shipped = false }",
        "sees = { owner = \"person\" }",
        "sees = { owner = false }",
        "sees = \"owner\"",
    ] {
        assert!(emit(&kind(&format!("{bad}\n")), "0.0.1").is_err(), "{bad}");
    }
}

const PARTS: &str = r#"
module = "drawing"
contract = "drawing@1.0.0"
contract_version = "1.0.0"

[[commands]]
capability = "drawing.add"
object = "drawings"
activity = "Update"

[[kinds]]
kind = "drawings"
object = "Drawing"

[[kinds.field]]
name = "shapes"
basic = "reference"
target = "Shape"
owned = true
multiple = true
max_parts = 200
label = "drawing.shapes"

[[kinds]]
kind = "shapes"
object = "Shape"

[[kinds.field]]
name = "label"
basic = "text"
label = "drawing.label"
"#;

#[test]
fn the_ceiling_of_the_owned_parts_of_a_field_is_known_and_reaches_commands_json() {
    let out = json(PARTS);
    assert_eq!(out["kinds"][0]["fields"][0]["max_parts"], 200);
    assert!(out["kinds"][1]["fields"][0].get("max_parts").is_none());
}

#[test]
fn a_ceiling_on_a_field_that_is_not_an_owned_reference_is_refused() {
    for broken in [
        PARTS.replace("owned = true\n", ""),
        PARTS.replace("basic = \"reference\"", "basic = \"text\""),
    ] {
        assert!(emit(&broken, "0.0.1").is_err());
    }
}

#[test]
fn a_ceiling_that_is_zero_negative_text_or_a_float_is_refused() {
    for bad in ["0", "-3", "\"many\"", "2.5"] {
        let broken = PARTS.replace("max_parts = 200", &format!("max_parts = {bad}"));
        assert!(emit(&broken, "0.0.1").is_err(), "{bad}");
    }
}
