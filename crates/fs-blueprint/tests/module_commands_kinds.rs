//! `[[kinds]]`, the top-level `owner` and the command flag `import` of `commands.toml`, read back with the reader of the contract (`fs_module`).

use fs_blueprint::module_commands::emit;
use fs_kernel_interfaces::object::{CheckedName, KindKey, KindName};
use fs_module::{read_commands, read_kinds, CommandKind, DeclaredKind};

/// `commands.toml` and `catalog/commands.json` of fs-module-person at 070cb217, byte for byte.
const PERSON: &str = include_str!("data/person-commands.toml");
const PERSON_COPY: &str = include_str!("data/person-commands.json");

const TOML: &str = r#"
module = "note"
contract = "note"
contract_version = "0.2.0"
owner = "optional"

[[commands]]
capability = "note.import"
object = "Note"
activity = "Create"
import = true

[[kinds]]
kind = "note"
object = "Note"
names = "title"
sets = [{ set = "records.read", version = 1 }]
absent = [{ function = "search", reason = "note.absent.search" }]
"#;

#[test]
fn the_declaration_of_person_is_emitted_as_its_installed_copy() {
    let out = emit(PERSON, "0.6.0").unwrap();
    // line ends of a Windows checkout count as `\n`
    assert_eq!(out, PERSON_COPY.replace("\r\n", "\n"));
    let people = DeclaredKind::new(KindKey::parse("people").unwrap())
        .for_object(KindName::parse("Person").unwrap())
        .named_by("name")
        .with_set("records.read", 1);
    assert_eq!(read_kinds(&out).unwrap(), vec![people]);
}

#[test]
fn kinds_owner_and_import_reach_the_host_as_written() {
    let out = emit(TOML, "1.0.0").unwrap();
    let note = DeclaredKind::new(KindKey::parse("note").unwrap())
        .for_object(KindName::parse("Note").unwrap())
        .named_by("title")
        .with_set("records.read", 1)
        .without("search", "note.absent.search");
    assert_eq!(read_kinds(&out).unwrap(), vec![note]);
    assert!(read_commands(&out, |_| CommandKind::Record).unwrap()[0].import);
    let json: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(json["owner"], "optional");
    emit(&TOML.replace("\"optional\"", "\"required\""), "1.0.0").unwrap();
}

#[test]
fn an_unknown_or_unclear_word_in_the_new_parts_fails_the_emit() {
    for (from, to, says) in [
        ("\"optional\"", "\"Optional\"", "`owner` has the wrong form"),
        ("\"optional\"", "true", "`owner` has the wrong form"),
        ("owner =", "ownr =", "unknown field `ownr`"),
        (
            "import = true",
            "import = \"yes\"",
            "`import` has the wrong form",
        ),
        ("import = true", "imports = true", "unknown field `imports`"),
        ("names =", "name =", "unknown field `name`"),
        (
            "object = \"Note\"\nnames",
            "object = \"note\"\nnames",
            "`object`",
        ),
        ("kind = \"note\"\n", "", "`kind` is missing"),
        ("version = 1", "version = 0", "`version` has the wrong form"),
        (
            "version = 1",
            "version = 4294967296",
            "`version` has the wrong form",
        ),
        ("version = 1 }", "version = 1, x = 1 }", "unknown field `x`"),
        (
            ", reason = \"note.absent.search\"",
            "",
            "`reason` is missing",
        ),
        ("function =", "word =", "unknown field `word`"),
        (
            "sets = [{ set = \"records.read\", version = 1 }]",
            "sets = [1]",
            "`sets` has the wrong form",
        ),
        (
            "[[kinds]]",
            "[[kinds]]\nkind = \"note\"\n\n[[kinds]]",
            "declared twice",
        ),
    ] {
        assert!(TOML.contains(from), "{from}");
        let e = emit(&TOML.replacen(from, to, 1), "1.0.0").unwrap_err();
        assert!(e.contains(says), "{says}: {e}");
    }
}
