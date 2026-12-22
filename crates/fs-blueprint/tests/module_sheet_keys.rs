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

#[test]
fn sees_accepts_the_published_source_only_as_true() {
    let kind = |extra: &str| {
        format!("module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = []\n\n[[kinds]]\nkind = \"notes\"\nobject = \"Note\"\nsets = [{{ set = \"records\", version = 1 }}]\n{extra}")
    };
    let list = json(&kind("sees = [{ shipped = true }, { published = true }]\n"));
    assert_eq!(list["kinds"][0]["sees"][1]["published"], true);
    for bad in [
        "sees = { published = false }",
        "sees = { published = true, shipped = true }",
        "sees = { published = true, of = \"x\" }",
    ] {
        assert!(emit(&kind(&format!("{bad}\n")), "0.0.1").is_err(), "{bad}");
    }
}

fn projected(extra: &str) -> String {
    format!("module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = [{{ capability = \"w\", object = \"Person\", activity = \"Read\" }}, {{ capability = \"people.find\", object = \"Person\", activity = \"Read\" }}]\n\n[[kinds]]\nkind = \"people\"\nobject = \"Person\"\nnames = \"title\"\nfield = [\n  {{ name = \"title\", basic = \"text\", label = \"t\" }},\n  {{ name = \"mail\", basic = \"text\", label = \"m\" }},\n  {{ name = \"pin\", basic = \"secret\", label = \"p\" }},\n]\nsets = [{{ set = \"records\", version = 1 }}]\n\n{extra}")
}

#[test]
fn projections_are_checked_against_the_declared_fields() {
    let ok = "[projections.card]\nwords = [\"people.find\"]\nkinds = [{ kind = \"people\", fields = [\"title\", \"mail\"] }]\n";
    let out = json(&projected(ok));
    assert_eq!(out["projections"]["card"]["kinds"][0]["fields"][1], "mail");
    for (bad, why) in [
        ("[projections.card]\nwords = [\"w\"]\nkinds = [{ kind = \"people\", fields = [\"mail\"] }]\n", "naming field not listed"),
        ("[projections.card]\nwords = [\"w\"]\nkinds = [{ kind = \"people\", fields = [\"title\", \"nope\"] }]\n", "unknown field"),
        ("[projections.card]\nwords = [\"w\"]\nkinds = [{ kind = \"people\", fields = [\"title\", \"pin\"] }]\n", "secret"),
        ("[projections.card]\nwords = [\"w\"]\nkinds = [{ kind = \"people\", fields = [\"title\", \"title\"] }]\n", "twice"),
        ("[projections.card]\nwords = [\"w\"]\nkinds = [{ kind = \"ghost\", fields = [\"title\"] }]\n", "unknown kind"),
        ("[projections.card]\nkinds = [{ kind = \"people\", fields = [\"title\"] }]\n", "no words"),
        ("[projections.card]\nwords = [\"w\"]\nkinds = []\n", "no kinds"),
        ("[projections.card]\nwords = [\"w\"]\nextra = 1\nkinds = [{ kind = \"people\", fields = [\"title\"] }]\n", "unknown key"),
    ] {
        assert!(emit(&projected(bad), "0.0.1").is_err(), "{why}");
    }
}

#[test]
fn the_person_sheet_fixture_of_c2_emits_what_the_host_reads() {
    let toml = "module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = [{ capability = \"people.names.get\", object = \"Person\", activity = \"Read\" }, { capability = \"people.names.find\", object = \"Person\", activity = \"Read\" }]\n\n\
[[kinds]]\nkind = \"people\"\nobject = \"Person\"\nai_access = \"no\"\nsees = [{ published = true }]\nsets = [{ set = \"records.read\", version = 1 }]\n\n\
[[kinds.field]]\nname = \"actorKind\"\nbasic = \"text\"\nread_only = true\nlabel = \"person.actor-kind\"\n\n\
[[kinds]]\nkind = \"profile\"\nobject = \"ContactProfile\"\nai_access = \"no\"\nnames = \"name\"\n\n\
[[kinds.field]]\nname = \"name\"\nbasic = \"text\"\nlabel = \"profile.name\"\n\n\
[[kinds.field]]\nname = \"describes\"\nbasic = \"text\"\nlabel = \"profile.describes\"\n\n\
[[kinds.field]]\nname = \"actorKind\"\nbasic = \"text\"\nlabel = \"person.actor-kind\"\n\n\
[projections.names]\nwords = [\"people.names.get\", \"people.names.find\"]\nkinds = [\n  { kind = \"profile\", fields = [\"name\", \"describes\", \"actorKind\"] },\n  { kind = \"people\", fields = [\"actorKind\"] },\n]\n";
    let out = json(toml);
    assert_eq!(out["kinds"][0]["sees"][0]["published"], true);
    assert_eq!(out["kinds"][1]["ai_access"], "no");
    let names = &out["projections"]["names"];
    assert_eq!(names["words"][1], "people.names.find");
    assert_eq!(names["kinds"][0]["fields"][2], "actorKind");
}

#[test]
fn a_projection_word_that_no_command_declares_is_refused() {
    let typo = "[projections.card]\nwords = [\"people.fnd\"]\nkinds = [{ kind = \"people\", fields = [\"title\"] }]\n";
    let err = emit(&projected(typo), "0.0.1").unwrap_err();
    assert!(err.contains("people.fnd"), "{err}");
    let ok = "[projections.card]\nwords = [\"people.find\", \"w\"]\nkinds = [{ kind = \"people\", fields = [\"title\"] }]\n";
    assert!(emit(&projected(ok), "0.0.1").is_ok());
}

#[test]
fn forms_of_a_kind_pass_as_name_at_version_and_a_bad_list_is_refused() {
    let kind = |extra: &str| {
        format!("module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = []\n\n[[kinds]]\nkind = \"notes\"\nobject = \"Note\"\nsets = [{{ set = \"records\", version = 1 }}]\n{extra}")
    };
    let out = json(&kind(
        "forms = [\"task-list@0.1.0\", \"task-card@1.2.3\"]\n",
    ));
    assert_eq!(out["kinds"][0]["forms"][1], "task-card@1.2.3");
    assert!(json(&kind(""))["kinds"][0].get("forms").is_none());
    for bad in [
        "forms = \"task-list@0.1\"",
        "forms = [\"task-list\"]",
        "forms = [\"@0.1\"]",
        "forms = [\"Task List@0.1\"]",
        "forms = [\"task-list@1\"]",
        "forms = [\"task-list@0.1.0\", \"task-list@0.2.0\"]",
        "forms = [\"task-list@0.1\"]",
        "forms = [\"1abc@1.0.0\"]",
        "forms = [3]",
    ] {
        assert!(emit(&kind(&format!("{bad}\n")), "0.0.1").is_err(), "{bad}");
    }
}

fn run_steps(extra: &str) -> String {
    format!("module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = []\n\n[[kinds]]\nkind = \"run-steps\"\nobject = \"RunStep\"\nextends = [\"history-entry\"]\nsets = []\nfield = [\n  {{ name = \"step\", basic = \"text\", read_only = true, label = \"run-step.step\" }},\n{extra}]\n")
}
const STAMPS: &str = "  { name = \"at\", basic = \"dateTime\", required = true, read_only = true, label = \"run-step.at\" },\n  { name = \"by\", basic = \"reference\", target = \"Person\", required = true, read_only = true, label = \"run-step.by\" },\n";

#[test]
fn a_kind_may_extend_the_history_entry_base() {
    let out = json(&run_steps(STAMPS));
    assert_eq!(out["kinds"][0]["extends"][0], "history-entry");
}

#[test]
fn a_history_kind_without_the_stamps_inherits_them_and_a_kept_word_or_a_writable_stamp_is_refused()
{
    // the base brings `at` and `by` read-only, so a kind that only lists its own fields still has them
    let inherited = json(&run_steps(""));
    let fields = inherited["kinds"][0]["fields"].as_array().unwrap();
    assert!(fields
        .iter()
        .any(|f| f["name"] == "at" && f["read_only"] == true));
    let kept =
        run_steps(STAMPS).replace("sets = []", "sets = [{ set = \"records\", version = 1 }]");
    assert!(emit(&kept, "0.0.1").unwrap_err().contains("sets"));
    let writable =
        run_steps(&STAMPS.replacen("required = true, read_only = true", "required = true", 1));
    assert!(emit(&writable, "0.0.1").is_err());
}
