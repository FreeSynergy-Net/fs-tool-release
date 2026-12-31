//! The check `tracked-lock`: the root Cargo.lock must be tracked before the TAG rows.
//!
//! Pattern: Conformance rows – one test per rule.

use fs_tool_checks::tracked_lock::{check, NAME};

#[test]
fn a_root_lock_passes() {
    assert_eq!(check("Cargo.toml\nCargo.lock\nsrc/lib.rs\n"), Ok(()));
}

#[test]
fn no_lock_is_refused_with_the_name_of_the_check() {
    let refusal = check("Cargo.toml\nsrc/lib.rs\n").unwrap_err();
    assert_eq!(refusal.check, NAME);
    assert!(refusal.reason.contains("Cargo.lock"));
}

#[test]
fn a_lock_deeper_in_the_tree_does_not_count() {
    assert!(check("Cargo.toml\nexample/Cargo.lock\nnot-Cargo.lock\n").is_err());
}

#[test]
fn an_empty_list_is_refused() {
    assert!(check("").is_err());
}

#[test]
fn a_file_name_with_a_space_around_it_is_another_file() {
    assert!(check("Cargo.lock \n").is_err());
    assert!(check(" Cargo.lock\n").is_err());
    assert!(check("Cargo.lock\t\n").is_err());
}

#[test]
fn windows_line_ends_are_fine() {
    assert_eq!(check("Cargo.toml\r\nCargo.lock\r\n"), Ok(()));
}
