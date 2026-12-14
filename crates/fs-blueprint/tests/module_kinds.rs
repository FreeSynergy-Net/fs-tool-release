//! Pattern: Specification by example (cut module-sheet §6 T1-T5, the emitter's share): `[[kinds]]` rows with `extends` and `field` are resolved at emit time by fs-types, a refused rule is an error of the emit, the published catalog carries the resolved fields.

use fs_blueprint::module_commands::{emit, emit_with};
use fs_blueprint::pinned_kinds::PinnedKinds;
use fs_types::describe::PublishedKinds;
use fs_types::{CheckedName, KindName};
use serde_json::Value;

const HEAD: &str = r#"
module = "calendar"
contract = "calendar"
contract_version = "0.1.0"

[[commands]]
capability = "event.find"
object = "Event"
activity = "Read"
"#;

fn sheet(kinds: &str) -> String {
    format!("{HEAD}\n{kinds}")
}

fn json(kinds: &str) -> Value {
    serde_json::from_str(&emit(&sheet(kinds), "1.0.0").unwrap()).unwrap()
}

fn refused(kinds: &str, code: &str) {
    let e = emit(&sheet(kinds), "1.0.0").unwrap_err();
    assert!(e.contains(code), "wanted `{code}` in: {e}");
}

fn names(kind: &Value) -> Vec<&str> {
    kind["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect()
}

const EVENT: &str = r#"
[[kinds]]
kind = "events"
object = "Event"
extends = ["Object"]
field = [
  { name = "start", basic = "dateTime", required = true, label = "event.start" },
  { name = "duration", basic = "duration", label = "event.duration" },
]
"#;

/// Two parents that both bring `start` (and, through `Object`, the same base fields), as the diamond of the cut.
fn diamond(second_start: &str) -> String {
    format!(
        r#"
[[kinds]]
kind = "dated"
object = "Dated"
extends = ["Object"]
field = [{{ name = "start", basic = "dateTime", required = true, label = "t.l" }}]
[[kinds]]
kind = "timed"
object = "Timed"
extends = ["Object"]
field = [{{ {second_start}, label = "t.l" }}]
[[kinds]]
kind = "meetings"
object = "Meeting"
extends = ["Dated", "Timed"]
field = [{{ name = "room", basic = "text", label = "t.l" }}]
"#
    )
}

#[test]
fn t1_a_kind_resolves_to_the_base_fields_and_its_own_base_first() {
    let out = json(EVENT);
    let kind = &out["kinds"][0];
    assert_eq!(
        names(kind),
        ["id", "published", "updated", "start", "duration"]
    );
    assert_eq!(kind["extends"], serde_json::json!(["Object"]));
    assert!(kind.get("field").is_none(), "the own rows are replaced");
    // N2: the base fields carry their facts, an old reader sees every field.
    assert_eq!(kind["fields"][0]["basic"], "objectId");
    assert_eq!(kind["fields"][0]["read_only"], true);
    assert_eq!(kind["fields"][3]["required"], true);
    assert_eq!(kind["fields"][3]["label"], "event.start");
    // what was written before still stands
    assert_eq!(kind["object"], "Event");
    assert_eq!(kind["standard"], "calendar");
}

#[test]
fn t1_the_emit_is_deterministic() {
    assert_eq!(
        emit(&sheet(EVENT), "1.0.0").unwrap(),
        emit(&sheet(EVENT), "1.0.0").unwrap()
    );
}

#[test]
fn t2_two_parents_with_the_same_field_give_one_field_in_listed_order() {
    let same = r#"name = "start", basic = "dateTime", required = true"#;
    let out = json(&diamond(same));
    assert_eq!(
        names(&out["kinds"][2]),
        ["id", "published", "updated", "start", "room"]
    );
    assert_eq!(
        out["kinds"][2]["extends"],
        serde_json::json!(["Dated", "Timed"])
    );
}

#[test]
fn t2_two_parents_that_disagree_are_refused() {
    refused(
        &diamond(r#"name = "start", basic = "dateTime""#),
        "parents-disagree",
    );
}

#[test]
fn t3_a_cycle_and_an_unknown_parent_are_errors_of_the_emit() {
    refused(
        r#"
[[kinds]]
kind = "a"
object = "A"
extends = ["B"]
[[kinds]]
kind = "b"
object = "B"
extends = ["A"]
"#,
        "cycle",
    );
    refused(
        r#"
[[kinds]]
kind = "a"
object = "A"
extends = ["Nobody"]
"#,
        "unknown-parent",
    );
}

#[test]
fn a_sheet_row_without_object_and_a_bad_word_are_refused() {
    refused(
        "[[kinds]]\nkind = \"a\"\nextends = [\"Object\"]\n",
        "need `object`",
    );
    refused(
        "[[kinds]]\nkind = \"a\"\nobject = \"A\"\nextends = [\"Object\"]\nfield = [{ name = \"x\", basic = \"nope\", label = \"t.l\" }]\n",
        "no basic type",
    );
    refused(
        "[[kinds]]\nkind = \"a\"\nobject = \"A\"\nfield = [{ name = \"x\", basic = \"text\", colour = 1, label = \"t.l\" }]\n",
        "unknown field `colour`",
    );
}

/// A parent with a required, editable, multiple-less `end`, a choice and a reference, and a child restating `line`.
fn child(restated: &str) -> String {
    let restated = if restated.contains("label") {
        restated.to_owned()
    } else {
        format!(r#"{restated}, label = "t.l""#)
    };
    format!(
        r#"
[[kinds]]
kind = "base"
object = "Base"
extends = ["Object"]
field = [
  {{ name = "end", basic = "dateTime", label = "t.l" }},
  {{ name = "must", basic = "text", required = true, label = "t.l" }},
  {{ name = "mood", basic = "choice", choices = ["a", "b"], label = "t.l" }},
  {{ name = "tags", basic = "keywords", multiple = true, label = "t.l" }},
]
[[kinds]]
kind = "sub"
object = "Sub"
extends = ["Base"]
field = [{{ {restated} }}]
"#
    )
}

#[test]
fn t4_narrowings_and_a_new_label_are_allowed() {
    for restated in [
        r#"name = "end", basic = "dateTime", required = true, label = "sub.end""#,
        r#"name = "mood", basic = "choice", choices = ["a"]"#,
        r#"name = "published", basic = "dateTime", read_only = true"#,
    ] {
        let out = json(&child(restated));
        let sub = &out["kinds"][1];
        // a restated field stays at its inherited place, nothing is added twice
        assert_eq!(
            names(sub),
            ["id", "published", "updated", "end", "must", "mood", "tags"]
        );
    }
}

#[test]
fn t4_every_widening_is_refused() {
    for (restated, widening) in [
        (r#"name = "end", basic = "text""#, "basic"),
        (r#"name = "tags", basic = "keywords""#, "multiple"),
        (
            r#"name = "published", basic = "dateTime""#,
            "read-only-to-editable",
        ),
        (r#"name = "must", basic = "text""#, "required-to-optional"),
        (
            r#"name = "mood", basic = "choice", choices = ["a", "c"]"#,
            "more-choices",
        ),
    ] {
        let e = emit(&sheet(&child(restated)), "1.0.0").unwrap_err();
        assert!(e.contains("not-narrowing"), "{restated}: {e}");
        assert!(
            e.contains(widening) || e.to_lowercase().contains(&widening.replace('-', "")),
            "{restated}: {e}"
        );
    }
}

#[test]
fn t5_the_catalog_read_back_is_the_resolved_description() {
    let parent = emit(&sheet(EVENT), "1.0.0").unwrap();
    let mut pinned = PinnedKinds::new();
    pinned.pin(&parent).unwrap();
    // another module: a kind that extends Event, a kind of the pinned catalog
    let other = r#"
module = "festival"
contract = "festival"
contract_version = "0.1.0"
[[commands]]
capability = "fair.find"
object = "Fair"
activity = "Read"
[[kinds]]
kind = "fairs"
object = "Fair"
extends = ["Event"]
field = [{ name = "stalls", basic = "integer", label = "t.l" }]
"#;
    let out: Value = serde_json::from_str(&emit_with(other, "1.0.0", &pinned).unwrap()).unwrap();
    assert_eq!(
        names(&out["kinds"][0]),
        ["id", "published", "updated", "start", "duration", "stalls"]
    );
    // without the pinned catalog the parent is unknown: a build error
    let e = emit(other, "1.0.0").unwrap_err();
    assert!(e.contains("unknown-parent"), "{e}");
    // the pinned kind equals what was written: pinning the child's catalog again gives the same fields
    let mut again = PinnedKinds::new();
    again.pin(&serde_json::to_string(&out).unwrap()).unwrap();
    let fair = KindName::parse("Fair").unwrap();
    let fair = again.kind(&fair).unwrap();
    assert_eq!(fair.fields.len(), 6);
    assert_eq!(fair.fields[3].name, "start");
    assert!(fair.fields[3].required);
    assert!(fair.fields[0].read_only);
}

#[test]
fn a_catalog_cannot_shadow_the_base_or_be_pinned_twice() {
    let parent = emit(&sheet(EVENT), "1.0.0").unwrap();
    let mut pinned = PinnedKinds::new();
    pinned.pin(&parent).unwrap();
    assert!(pinned.pin(&parent).is_err());
    let shadow = parent.replace("\"Event\"", "\"Object\"");
    assert!(PinnedKinds::new().pin(&shadow).is_err());
}
