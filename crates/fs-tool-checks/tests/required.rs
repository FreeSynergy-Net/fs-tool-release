//! The required list of the tool (`data/required-checks.toml`) against the closed name list, and the rows of the reader.
//!
//! Pattern: Conformance rows – one test per rule.

use std::fs;
use std::path::Path;

use fs_tool_checks::{tracked_lock, Required, RequiredError, NAMES};

fn shipped() -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/required-checks.toml"),
    )
    .unwrap()
}

#[test]
fn the_shipped_list_is_valid_and_names_the_library_and_land_kinds() {
    let list = Required::parse(&shipped()).unwrap();
    assert_eq!(list.for_kind("library"), Some(vec!["tracked-lock"]));
    assert_eq!(list.for_kind("land"), Some(vec!["carry-proof"]));
    assert_eq!(list.for_kind("no-such-kind"), None);
}

#[test]
fn every_check_name_is_named_once_and_has_a_module() {
    let mut sorted = NAMES.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), NAMES.len(), "a name is listed twice");
    assert!(NAMES.contains(&tracked_lock::NAME));
}

#[test]
fn an_unknown_check_is_refused() {
    let text = "[[kind]]\nname = \"library\"\nrequired = [\"no-such-check\"]\n";
    assert_eq!(
        Required::parse(text).unwrap_err(),
        RequiredError::UnknownCheck {
            kind: "library".into(),
            check: "no-such-check".into()
        }
    );
}

#[test]
fn a_kind_twice_a_check_twice_an_empty_kind_and_a_stray_key_are_refused() {
    let twice = "[[kind]]\nname = \"a\"\nrequired = [\"tracked-lock\"]\n[[kind]]\nname = \"a\"\nrequired = [\"tracked-lock\"]\n";
    assert_eq!(
        Required::parse(twice).unwrap_err(),
        RequiredError::DuplicateKind("a".into())
    );
    let repeat = "[[kind]]\nname = \"a\"\nrequired = [\"tracked-lock\", \"tracked-lock\"]\n";
    assert_eq!(
        Required::parse(repeat).unwrap_err(),
        RequiredError::BadRequired("a".into())
    );
    let empty = "[[kind]]\nname = \"a\"\nrequired = []\n";
    assert_eq!(
        Required::parse(empty).unwrap_err(),
        RequiredError::BadRequired("a".into())
    );
    let stray = "[[kind]]\nname = \"a\"\nrequired = [\"tracked-lock\"]\nextra = 1\n";
    assert!(matches!(
        Required::parse(stray),
        Err(RequiredError::Shape(_))
    ));
}

#[test]
fn an_empty_kind_name_and_an_empty_list_of_kinds_are_refused() {
    let blank = "[[kind]]\nname = \" \"\nrequired = [\"tracked-lock\"]\n";
    assert_eq!(
        Required::parse(blank).unwrap_err(),
        RequiredError::EmptyName
    );
    assert_eq!(
        Required::parse("kind = []\n").unwrap_err(),
        RequiredError::EmptyName
    );
}

#[test]
fn the_required_list_stays_a_guarded_file_of_the_security_list() {
    let text = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/security-list.toml"),
    )
    .unwrap();
    let list: toml::Table = text.parse().unwrap();
    let guarded = list["guarded-file"].as_array().unwrap();
    assert!(
        guarded.iter().any(|f| {
            f["repo"].as_str() == Some("FreeSynergy-Net/fs-tool-release")
                && f["path"].as_str() == Some("data/required-checks.toml")
        }),
        "data/required-checks.toml must stay a [[guarded-file]] while no code reads it mechanically"
    );
}
