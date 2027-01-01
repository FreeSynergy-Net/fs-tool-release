//! The add-only rule of the required list: the list under test keeps every kind and every check of the pinned one.
//!
//! Pattern: Conformance rows – one test per rule.

use fs_tool_checks::{Required, RequiredError};

fn list(text: &str) -> Required {
    Required::parse(text).unwrap()
}

const BASE: &str = "[[kind]]\nname = \"library\"\nrequired = [\"tracked-lock\"]\n";

#[test]
fn the_same_list_is_add_only() {
    assert_eq!(Required::add_only(&list(BASE), &list(BASE)), Ok(()));
}

#[test]
fn a_new_kind_and_a_new_check_are_allowed() {
    let next = format!("{BASE}[[kind]]\nname = \"land\"\nrequired = [\"carry-proof\"]\n");
    assert_eq!(Required::add_only(&list(BASE), &list(&next)), Ok(()));
    let more = "[[kind]]\nname = \"library\"\nrequired = [\"tracked-lock\", \"carry-proof\"]\n";
    assert_eq!(Required::add_only(&list(BASE), &list(more)), Ok(()));
}

#[test]
fn a_lost_kind_is_refused() {
    let next = "[[kind]]\nname = \"land\"\nrequired = [\"carry-proof\"]\n";
    assert_eq!(
        Required::add_only(&list(BASE), &list(next)),
        Err(RequiredError::Lost {
            kind: "library".into(),
            check: None
        })
    );
}

#[test]
fn a_lost_check_is_refused() {
    let previous = "[[kind]]\nname = \"library\"\nrequired = [\"tracked-lock\", \"carry-proof\"]\n";
    assert_eq!(
        Required::add_only(&list(previous), &list(BASE)),
        Err(RequiredError::Lost {
            kind: "library".into(),
            check: Some("carry-proof".into())
        })
    );
}
