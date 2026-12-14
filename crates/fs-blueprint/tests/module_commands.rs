//! OM-4c-4: `commands.toml` becomes `catalog/commands.json`, and the check of the two.

use fs_blueprint::module_commands::{check, emit, write};
use std::path::{Path, PathBuf};

const TOML: &str = r#"
module = "note"
contract = "note"
contract_version = "0.2.0"
form_source_level = 2

[[commands]]
capability = "note.create"
object = "Note"
activity = "Create"
access = "write"
help = { topic = "note.create", text = { en = "Make a note.", de = "Eine Notiz anlegen." } }
one_of = [["title", "id"]]

[[commands.params]]
path = "title"
type = "text"
order = 1.5
choices = [{ value = "a", label = "note.a" }]
source = { form = "list", scope = "{id}" }

[[commands]]
capability = "note.delete"
object = "Note"
activity = "Delete"
human_only = true

# The shape person 0.6.x declares for a command that wants the revision, and a parameter the host carries.
[[commands]]
capability = "note.update"
object = "Note"
activity = "Update"
call = "FormSource.invoke"
access = "write"
expect = "required"

[[commands.params]]
path = "revision"
type = "text"
carried = true
"#;

fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("module-commands-{name}"));
    drop(std::fs::remove_dir_all(&d));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("Cargo.toml"),
        "[workspace.package]\nversion = \"0.3.2\"\n",
    )
    .unwrap();
    std::fs::write(d.join("commands.toml"), TOML).unwrap();
    d
}

fn copy(d: &Path) -> String {
    std::fs::read_to_string(d.join("catalog/commands.json")).unwrap()
}

#[test]
fn the_copy_has_the_facts_of_the_source_and_the_version_of_the_package() {
    let d = folder("facts");
    write(&d, None).unwrap();
    let json: serde_json::Value = serde_json::from_str(&copy(&d)).unwrap();
    assert_eq!(json["version"], "0.3.2");
    assert_eq!(json["contract_version"], "0.2.0");
    let c = &json["commands"];
    assert_eq!(c[0]["capability"], "note.create");
    assert_eq!(c[0]["object"], "Note");
    assert_eq!(c[0]["activity"], "Create");
    assert_eq!(c[0].get("human_only"), None);
    assert_eq!(c[0]["params"][0]["order"], 1.5);
    assert_eq!(c[1]["human_only"], true);
    assert_eq!(c[2]["expect"], "required");
    assert_eq!(c[2]["params"][0]["carried"], true);
    check(&d, None).unwrap();
    // a second run writes the same bytes; a Windows checkout is still in order
    let first = copy(&d);
    write(&d, None).unwrap();
    assert_eq!(copy(&d), first);
    std::fs::write(d.join("catalog/commands.json"), first.replace('\n', "\r\n")).unwrap();
    check(&d, None).unwrap();
}

#[test]
fn a_command_without_object_or_activity_and_every_unclear_word_fails_the_emit() {
    for (from, to, says) in [
        (
            "object = \"Note\"\nactivity = \"Create\"",
            "activity = \"Create\"",
            "`object` is missing",
        ),
        ("activity = \"Delete\"\n", "", "`activity` is missing"),
        (
            "activity = \"Delete\"",
            "activity = \" \"",
            "`activity` has the wrong form",
        ),
        (
            "human_only = true",
            "human_onyl = true",
            "unknown field `human_onyl`",
        ),
        (
            "human_only = true",
            "human_only = \"yes\"",
            "`human_only` has the wrong form",
        ),
        (
            "capability = \"note.delete\"",
            "capability = \"note.create\"",
            "declared twice",
        ),
        (
            "contract_version = \"0.2.0\"\n",
            "",
            "`contract_version` is missing",
        ),
        (
            "module = \"note\"",
            "module = \"note\"\nversion = \"9.9.9\"",
            "unknown field `version`",
        ),
        ("type = \"text\"", "typ = \"text\"", "unknown field `typ`"),
        (
            "expect = \"required\"",
            "expect = \"optional\"",
            "`expect` has the wrong form (allowed: none, required)",
        ),
        (
            "expect = \"required\"",
            "expect = true",
            "`expect` has the wrong form (allowed: none, required)",
        ),
        (
            "carried = true",
            "carried = \"yes\"",
            "`carried` has the wrong form",
        ),
        ("order = 1.5", "order = nan", "`order` has the wrong form"),
        (
            "label = \"note.a\"",
            "lable = \"note.a\"",
            "`choices` has the wrong form",
        ),
        (
            "topic = \"note.create\"",
            "topic = 2026-12-07",
            "`help` has the wrong form",
        ),
    ] {
        assert!(TOML.contains(from), "{from}");
        let e = emit(&TOML.replacen(from, to, 1), "1.0.0").unwrap_err();
        assert!(e.contains(says), "{says}: {e}");
    }
}

#[test]
fn a_hand_written_copy_beside_the_source_is_refused_and_kept() {
    let d = folder("hand");
    std::fs::create_dir_all(d.join("catalog")).unwrap();
    std::fs::write(d.join("catalog/commands.json"), "{\"commands\":[]}").unwrap();
    assert!(check(&d, None).unwrap_err().contains("two sources"));
    assert!(write(&d, None).unwrap_err().contains("two sources"));
    assert_eq!(copy(&d), "{\"commands\":[]}");
    // without a source the hand-written JSON stays the source
    std::fs::remove_file(d.join("commands.toml")).unwrap();
    check(&d, None).unwrap();
}

#[test]
fn a_copy_that_differs_in_a_fact_a_key_or_the_version_is_red() {
    let d = folder("stale");
    assert!(check(&d, None).unwrap_err().contains("is missing"));
    write(&d, None).unwrap();
    let good = copy(&d);
    for (from, to) in [
        ("\"human_only\": true", "\"human_only\": false"),
        ("note.delete", "note.drop"),
        ("0.3.2", "0.3.1"),
    ] {
        std::fs::write(d.join("catalog/commands.json"), good.replace(from, to)).unwrap();
        assert!(check(&d, None).unwrap_err().contains("differ"), "{from}");
    }
    std::fs::write(d.join("catalog/commands.json"), &good).unwrap();
    std::fs::remove_file(d.join("commands.toml")).unwrap();
    assert!(check(&d, None).unwrap_err().contains("is missing"));
    std::fs::write(d.join("catalog/commands.toml"), TOML).unwrap();
    assert!(check(&d, None).unwrap_err().contains("outside catalog/"));
}

#[test]
fn the_version_is_given_only_for_a_folder_without_a_cargo_toml() {
    let d = folder("version");
    let run = |args: &[&str]| {
        let words: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        fs_blueprint::cli::run(&words, &mut out, &mut err)
    };
    let at = d.to_str().unwrap();
    assert_eq!(run(&["commands", at, "--pkg-version", "9.9.9"]), 2);
    assert_eq!(run(&["commands", at, "--check"]), 1);
    assert_eq!(run(&["commands", at]), 0);
    assert_eq!(run(&["commands", at, "--check"]), 0);
    std::fs::remove_file(d.join("Cargo.toml")).unwrap();
    assert_eq!(run(&["commands", at]), 1);
    assert_eq!(run(&["commands", at, "--pkg-version", "9.9.9"]), 0);
    assert!(copy(&d).contains("\"version\": \"9.9.9\""));
}

const SEAT: &str = "[[commands]]\ncapability = \"note.facts\"\nobject = \"Note\"\nactivity = \"Read\"\nseat_only = true\n";

fn with_seat(name: &str, extra: &str) -> PathBuf {
    let d = folder(name);
    std::fs::write(d.join("commands.toml"), format!("{TOML}\n{SEAT}{extra}")).unwrap();
    d
}

#[test]
fn a_seat_only_command_is_emitted_with_the_key_and_the_check_agrees() {
    let d = with_seat("seat", "");
    write(&d, None).unwrap();
    let json: serde_json::Value = serde_json::from_str(&copy(&d)).unwrap();
    assert_eq!(json["commands"][3]["seat_only"], true);
    assert_eq!(json["commands"][0].get("seat_only"), None);
    check(&d, None).unwrap();
}

#[test]
fn seat_only_with_human_only_or_with_reads_is_refused_by_name() {
    for (extra, says) in [
        (
            "human_only = true\n",
            "`human_only` and `seat_only` exclude each other",
        ),
        (
            "reads = \"Note\"\n",
            "`seat_only` and `reads` exclude each other",
        ),
    ] {
        let d = with_seat("seat-bad", extra);
        let e = emit(
            &std::fs::read_to_string(d.join("commands.toml")).unwrap(),
            "0.3.2",
        )
        .unwrap_err();
        assert!(e.contains(says), "{e}");
    }
}
