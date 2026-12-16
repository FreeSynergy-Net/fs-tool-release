//! V0-c: `[vault] runs_with` of `commands.toml` reaches the catalog through the one emitter, a vault access spec is parsed once into an `AccessKind`, an unknown kind is no access.

use fs_blueprint::module_commands::emit;
use fs_blueprint::module_vault::{access_in_catalog, parse_access, runs_with};
use fs_module::{read_commands, CommandKind};
use fs_types::CheckedName;

const BASE: &str = r#"
module = "broadcast"
contract = "broadcast"
contract_version = "0.1.0"

[[commands]]
capability = "broadcast.start"
object = "Stream"
activity = "Create"
"#;

fn with_vault(words: &str) -> String {
    format!("{BASE}\n[vault]\nruns_with = {words}\n")
}

#[test]
fn runs_with_reaches_the_catalog_entry() {
    let out = emit(&with_vault("[\"stream-key\", \"api-token\"]"), "0.1.0").unwrap();
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        json["vault"]["runs_with"],
        serde_json::json!(["stream-key", "api-token"])
    );
    let kinds: Vec<String> = runs_with(&out)
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(kinds, ["stream-key", "api-token"]);
    // the reader of the host still reads the commands
    read_commands(&out, |_| CommandKind::default()).unwrap();
}

#[test]
fn a_module_without_vault_is_unchanged() {
    let out = emit(BASE, "0.1.0").unwrap();
    assert!(!out.contains("vault"));
    assert_eq!(runs_with(&out).unwrap().len(), 0);
    assert_eq!(out, emit(BASE, "0.1.0").unwrap(), "byte-stable");
}

#[test]
fn a_bad_or_doubled_runs_with_word_is_a_build_error() {
    for (words, says) in [
        ("[\"Stream Key\"]", "no entry kind"),
        ("[\"a\", \"a\"]", "twice"),
        ("\"stream-key\"", "no list"),
    ] {
        let err = emit(&with_vault(words), "0.1.0").unwrap_err();
        assert!(err.contains(says), "{words}: {err}");
    }
    let unknown = format!("{BASE}\n[vault]\nruns_with = []\nmore = 1\n");
    assert!(emit(&unknown, "0.1.0")
        .unwrap_err()
        .contains("unknown field"));
}

#[test]
fn a_spec_text_is_parsed_once_into_typed_kinds() {
    let field = parse_access("person-field", "fs-broadcast", "stream-key");
    assert_eq!(field.key(), "person-field");
    assert_eq!(field.package().unwrap().as_str(), "fs-broadcast");
    assert_eq!(field.part().unwrap().as_str(), "stream-key");
    assert_eq!(
        field.name().unwrap().as_str(),
        "field:fs-broadcast/stream-key"
    );
    let runner = parse_access("runner", "fs-module-broadcast", "");
    assert_eq!(runner.key(), "runner");
    assert_eq!(
        runner.name().unwrap().as_str(),
        "runner:fs-module-broadcast"
    );
}

#[test]
fn an_unknown_kind_or_a_bad_name_is_no_access() {
    for (kind, package, part) in [
        ("group-runner", "fs-module-broadcast", ""),
        ("", "", ""),
        ("runner", "not a name", ""),
        ("runner", "fs-module-broadcast", "extra"),
        ("person-field", "fs-broadcast", ""),
    ] {
        let none = parse_access(kind, package, part);
        assert_eq!(none.key(), "none", "{kind}/{package}/{part}");
        assert!(none.name().is_none());
    }
}

#[test]
fn a_runner_is_resolved_only_with_the_runs_with_of_its_own_catalog() {
    let out = emit(&with_vault("[\"stream-key\"]"), "0.1.0").unwrap();
    let own = access_in_catalog(&out, "runner", "broadcast", "");
    assert_eq!(own.key(), "runner");
    assert_eq!(own.runs_with().len(), 1);
    assert_eq!(own.runs_with()[0].to_string(), "stream-key");
    // another module's name, or a catalog that is no JSON: no access
    assert_eq!(access_in_catalog(&out, "runner", "other", "").key(), "none");
    assert_eq!(
        access_in_catalog("{", "runner", "broadcast", "").key(),
        "none"
    );
    // a person field needs no runs_with
    assert_eq!(
        access_in_catalog(&out, "person-field", "fs-broadcast", "stream-key").key(),
        "person-field"
    );
}

/// The name of the variant of a typed problem (its `Debug` starts with it).
fn variant<E: std::fmt::Debug>(e: &E) -> String {
    format!("{e:?}")
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn emitted_problem(words: &str) -> String {
    let problem = fs_blueprint::module_vault::declared_in(&with_vault(words)).unwrap_err();
    variant(&problem)
}

#[test]
fn build_side_refuses_with_a_typed_problem() {
    assert_eq!(emitted_problem("[\"a\", 1]"), "NotAWord");
    assert_eq!(emitted_problem("\"stream-key\""), "NotAnArray");
    assert_eq!(emitted_problem("[\"Bad Word\"]"), "NotAnEntryKind");
    assert_eq!(emitted_problem("[\"a\", \"a\"]"), "Doubled");
    let more = format!("{BASE}\n[vault]\nruns_with = []\nmore = 1\n");
    let problem = fs_blueprint::module_vault::declared_in(&more).unwrap_err();
    assert_eq!(variant(&problem), "UnknownKey");
    // and the emit says it as a build error
    for words in ["[\"a\", 1]", "\"x\""] {
        assert!(emit(&with_vault(words), "0.1.0").is_err());
    }
    assert!(emit(&more, "0.1.0").unwrap_err().contains("more"));
}

#[test]
fn the_installed_catalog_is_read_strictly_too() {
    let problem = |json: &str| variant(&runs_with(json).unwrap_err());
    assert_eq!(problem(r#"{"vault":{"runs_with":"x"}}"#), "NotAnArray");
    assert_eq!(problem(r#"{"vault":{"runs_with":["a",1]}}"#), "NotAWord");
    assert_eq!(problem("{"), "NotJson");
}

#[test]
fn an_unknown_access_kind_is_a_build_error_but_a_none_when_read() {
    let build = fs_blueprint::module_vault::build_access("group-runner", "fs-module-x", "");
    assert_eq!(variant(&build.unwrap_err()), "UnknownAccessKind");
    let bad = fs_blueprint::module_vault::build_access("runner", "not a name", "");
    assert_eq!(variant(&bad.unwrap_err()), "BadAccessName");
    assert!(fs_blueprint::module_vault::build_access("runner", "fs-module-x", "").is_ok());
    assert_eq!(
        parse_access("group-runner", "fs-module-x", "").key(),
        "none"
    );
}
