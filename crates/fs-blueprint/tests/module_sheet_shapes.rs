//! Pattern: Arrange-Act-Assert (the sheet keys of the object layer, step 2: the `published` source of `sees`, `projections`, the kind key `forms` and the base kind `history-entry`).

use fs_blueprint::module_commands::emit;
use serde_json::Value;

fn json(text: &str) -> Value {
    serde_json::from_str(&emit(text, "0.0.1").expect("emits")).expect("json")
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
        "forms = [\"task-list@01.0.0\"]",
        &format!("forms = [\"a{}@1.0.0\"]", "b".repeat(64)),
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

#[test]
fn a_projection_lists_the_page_forms_that_may_read_it() {
    let with = |forms: &str| {
        projected(&format!(
            "[projections.card]\nwords = [\"w\"]\nforms = {forms}\nkinds = [{{ kind = \"people\", fields = [\"title\"] }}]\n"
        ))
    };
    let out = json(&with("[\"persons@1.0.0\", \"person@1.0.0\"]"));
    assert_eq!(out["projections"]["card"]["forms"][1], "person@1.0.0");
    for bad in [
        "[]",
        "\"persons@1.0.0\"",
        "[\"persons@1\"]",
        "[\"a@1.0.0\", \"a@2.0.0\"]",
    ] {
        assert!(emit(&with(bad), "0.0.1").is_err(), "{bad}");
    }
    // a form of a hosted kind is no page form
    let hosted = with("[\"task-list@1.0.0\"]").replace(
        "sets = [{ set = \"records\", version = 1 }]\n",
        "forms = [\"task-list@1.0.0\"]\nsets = [{ set = \"records\", version = 1 }]\n",
    );
    assert!(emit(&hosted, "0.0.1").unwrap_err().contains("hosted kind"));
    // the same name with another version is the same form
    let other = hosted.replace(
        "forms = [\"task-list@1.0.0\"]\nkinds",
        "forms = [\"task-list@1.0.1\"]\nkinds",
    );
    assert!(emit(&other, "0.0.1").unwrap_err().contains("hosted kind"));
}

#[test]
fn the_tool_writes_the_catalog_version_and_the_sheet_author_may_not() {
    let sheet = "module = \"x\"\ncontract = \"x\"\ncontract_version = \"0.1.0\"\ncommands = []\n";
    let out = json(sheet);
    assert_eq!(out["catalog_version"], "1.0.0");
    assert_ne!(out["catalog_version"], out["version"]);
    assert_ne!(out["catalog_version"], out["contract_version"]);
    let own = format!("catalog_version = \"1.0.0\"\n{sheet}");
    assert!(emit(&own, "0.0.1").unwrap_err().contains("catalog_version"));
}
