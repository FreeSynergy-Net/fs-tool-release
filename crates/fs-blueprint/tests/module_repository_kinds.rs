//! Pattern: Arrange-Act-Assert (cut repository-kinds step `RP7b`: the kind keys `gives` and `exportable` reach commands.json; a secret field on `Repository` or `Platform` is refused).

use fs_blueprint::module_commands::emit;
use serde_json::{json, Value};

const SHEET: &str = r#"
module = "repository"
contract = "repository@1.0.0"
contract_version = "1.0.0"

[[commands]]
capability = "repository.add"
object = "repositories"
activity = "Create"

[[kinds]]
kind = "repositories"
object = "Repository"
exportable = true
sets = [{ set = "records", version = 1 }]
gives = [{ item = "package", fields = ["name", "version"] }, { item = "event", fields = ["title"] }]

[[kinds.field]]
name = "title"
basic = "text"
label = "repository.field.title"
"#;

fn json_of(text: &str) -> Value {
    serde_json::from_str(&emit(text, "0.0.1").expect("emits")).expect("json")
}

#[test]
fn gives_and_exportable_reach_commands_json() {
    let out = json_of(SHEET);
    assert_eq!(out["kinds"][0]["exportable"], json!(true));
    assert_eq!(out["kinds"][0]["gives"][0]["item"], "package");
    assert_eq!(out["kinds"][0]["gives"][1]["fields"], json!(["title"]));
}

#[test]
fn exportable_absent_stays_absent() {
    let out = json_of(&SHEET.replace("exportable = true\n", ""));
    assert!(out["kinds"][0].get("exportable").is_none());
}

#[test]
fn broken_gives_or_exportable_are_refused() {
    for broken in [
        SHEET.replace("exportable = true", "exportable = \"yes\""),
        SHEET.replace("fields = [\"title\"]", "fields = []"),
        SHEET.replace(
            "{ item = \"event\", fields = [\"title\"] }",
            "{ item = \"package\", fields = [\"x\"] }",
        ),
        SHEET.replace("item = \"event\"", "kind = \"event\""),
    ] {
        assert!(emit(&broken, "0.0.1").is_err(), "{broken}");
    }
}

#[test]
fn a_secret_field_on_repository_or_platform_is_refused() {
    for object in ["Repository", "Platform"] {
        let sheet = SHEET.replace("object = \"Repository\"", &format!("object = \"{object}\""));
        let secret = format!("{sheet}\n[[kinds.field]]\nname = \"token\"\nbasic = \"secret\"\nlabel = \"repository.field.token\"\n");
        let err = emit(&secret, "0.0.1").expect_err("refused");
        assert!(err.contains("token") && err.contains("secret"), "{err}");
    }
    let other = SHEET.replace("object = \"Repository\"", "object = \"Vault\"");
    let ok = format!("{other}\n[[kinds.field]]\nname = \"token\"\nbasic = \"secret\"\nlabel = \"repository.field.token\"\n");
    assert!(emit(&ok, "0.0.1").is_ok());
}

const CHAIN: &str = r#"
module = "repository"
contract = "repository@1.0.0"
contract_version = "1.0.0"

[[commands]]
capability = "repository.add"
object = "repositories"
activity = "Create"

[[kinds]]
kind = "repositories"
object = "Repository"
standard = "repository@1.0.0"
label = "repository"
extends = ["Object"]

[[kinds]]
kind = "packages"
object = "PackageRepository"
extends = ["Repository"]

[[kinds]]
kind = "mirrors"
object = "MirrorRepository"
extends = ["PackageRepository"]
"#;

const SECRET: &str =
    "\n[[kinds.field]]\nname = \"token\"\nbasic = \"secret\"\nlabel = \"repository.field.token\"\n";

#[test]
fn a_kind_extending_repository_at_any_depth_may_hold_no_secret() {
    assert!(emit(CHAIN, "0.0.1").is_ok(), "the chain itself is fine");
    // own secret on a child, and on a grandchild
    let child = CHAIN.replace(
        "extends = [\"Repository\"]",
        &format!("extends = [\"Repository\"]{SECRET}"),
    );
    assert!(emit(&child, "0.0.1").expect_err("child").contains("token"));
    let grandchild = format!("{CHAIN}{SECRET}");
    assert!(emit(&grandchild, "0.0.1")
        .expect_err("grandchild")
        .contains("token"));
}

#[test]
fn an_inherited_secret_is_refused_on_the_kind_that_gets_it() {
    // the secret sits on a kind outside the list, a repository kind extends it
    let sheet = CHAIN.replace(
        "[[kinds]]\nkind = \"repositories\"",
        &format!(
            "[[kinds]]\nkind = \"keys\"\nobject = \"KeyHolder\"\nstandard = \"repository@1.0.0\"\nlabel = \"keys\"\nextends = [\"Object\"]{SECRET}\n[[kinds]]\nkind = \"repositories\""
        ),
    ).replace("extends = [\"Object\"]\n\n[[kinds]]\nkind = \"packages\"", "extends = [\"Object\", \"KeyHolder\"]\n\n[[kinds]]\nkind = \"packages\"");
    let err = emit(&sheet, "0.0.1").expect_err("inherited secret refused");
    assert!(err.contains("token") && err.contains("secret"), "{err}");
}
