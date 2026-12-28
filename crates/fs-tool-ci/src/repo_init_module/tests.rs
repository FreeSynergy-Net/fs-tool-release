//! Pattern: Arrange-Act-Assert (kit rows) of the sheet release caller: the produced YAML is parsed, never only searched; an example that cannot be edited safely is refused.

use super::sheet_release;

const EXAMPLE: &str = include_str!("../../../../examples/callers/library-release.yml");

fn produced() -> serde_norway::Value {
    let text = sheet_release(EXAMPLE, "game", "fs-components").expect("a sheet caller");
    serde_norway::from_str(&text).expect("valid YAML")
}

#[test]
fn the_produced_caller_has_the_exact_structure() {
    let doc = produced();
    let job = &doc["jobs"]["release"];
    assert_eq!(job["with"]["kind"], "module");
    assert_eq!(job["with"]["name"], "game");
    assert_eq!(job["with"]["macos"], false);
    assert_eq!(job["with"]["windows-targets"], "x86_64");
    let keys = |v: &serde_norway::Value| {
        let mut k: Vec<String> = v
            .as_mapping()
            .expect("a mapping")
            .keys()
            .map(|k| k.as_str().expect("a key").to_string())
            .collect();
        k.sort();
        k
    };
    assert_eq!(keys(&job["secrets"]), ["GPG_PASSPHRASE", "GPG_PRIVATE_KEY"]);
    assert_eq!(
        keys(&job["permissions"]),
        [
            "actions",
            "attestations",
            "contents",
            "id-token",
            "packages"
        ]
    );
    assert_eq!(job["permissions"]["contents"], "write");
    assert_eq!(doc["permissions"]["contents"], "read");
    assert_eq!(keys(&doc["permissions"]), ["contents"]);
}

#[test]
fn the_header_says_what_a_sheet_module_releases() {
    let text = sheet_release(EXAMPLE, "game", "fs-components").unwrap();
    assert!(text.contains("signed noarch RPM"), "{text}");
    assert!(!text.contains("pure library"), "{text}");
    assert!(
        !text.contains("library mode"),
        "no carried comment about library mode: {text}"
    );
}

#[test]
fn an_example_with_a_trailing_job_key_or_its_own_secrets_is_refused() {
    let tail = format!("{EXAMPLE}\n    timeout-minutes: 30\n");
    assert!(sheet_release(&tail, "game", "fs-components").is_err());
    let own = format!("{EXAMPLE}\n    secrets: inherit\n");
    assert!(sheet_release(&own, "game", "fs-components").is_err());
    let none = EXAMPLE.replace(
        "      actions: read\n      contents: write\n",
        "      contents: write\n",
    );
    assert!(sheet_release(&none, "game", "fs-components").is_err());
}

#[test]
fn a_program_release_caller_is_a_data_release_with_the_repo_name_and_the_same_rights() {
    let text = super::program_release(EXAMPLE, "fs-people").expect("a program caller");
    let doc: serde_norway::Value = serde_norway::from_str(&text).expect("valid YAML");
    let job = &doc["jobs"]["release"];
    assert_eq!(job["with"]["kind"], "data");
    assert_eq!(job["with"]["name"], "fs-people");
    assert_eq!(job["with"]["macos"], false);
    assert_eq!(job["with"]["windows-targets"], "x86_64");
    assert_eq!(job["permissions"]["id-token"], "write");
    assert_eq!(doc["permissions"]["contents"], "read");
    assert!(text.starts_with("# Release of the program `fs-people`"));
    assert!(!text.contains("sheet") && !text.contains("kind: module"));
    // an example that cannot be edited safely is refused, as for the sheet caller
    let none = EXAMPLE.replace("name: fs-components", "name: other");
    assert!(super::program_release(&none, "fs-people").is_err());
}
