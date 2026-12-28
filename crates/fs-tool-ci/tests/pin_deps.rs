//! Pattern: Arrange-Act-Assert (the command `pin-deps`: a dependency gets the given minimum, layout and comments stay, a minimum is NEVER lowered, `--check` writes nothing).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use fs_tool_ci::pin_deps::{edit as edit_with, run, Outcome, PinDepsArgs};

fn none() -> BTreeMap<String, String> {
    BTreeMap::new()
}

/// The plain edit (no retired names): the new text and what happened.
fn edit(text: &str, set: &[(String, String)]) -> (String, Vec<(String, Outcome)>) {
    let e = edit_with(text, set, &none());
    (e.text, e.done)
}

fn set(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| ((*a).into(), (*b).into()))
        .collect()
}

const TOML: &str = r#"[package]
name = "fs-demo"
version = "0.1.0"

[dependencies]
fs-rpc = { version = "0.7.0", registry = "freesynergy" } # the door
fs-kernel-types = "0.1"
fs-kernel-interfaces = { version = "0.8.6", registry = "freesynergy", features = ["x"] }
fs-rpc-extra = { version = "0.1.0", registry = "freesynergy" }
fs-settings = { version = ">=0.11.0, <0.13.0", registry = "freesynergy" }

[dependencies.fs-objects]
version = "0.2.1"
features = ["v5"]
"#;

fn asked() -> Vec<(String, String)> {
    set(&[
        ("fs-rpc", "0.14.4"),
        ("fs-kernel-types", "0.2.5"),
        ("fs-kernel-interfaces", "0.8.5"),
        ("fs-settings", "0.15.1"),
        ("fs-objects", "0.5.1"),
        ("fs-demo", "9.9.9"),
    ])
}

#[test]
fn every_form_of_a_dependency_line_gets_the_minimum_and_nothing_else_changes() {
    let (new, done) = edit(TOML, &asked());
    assert!(
        new.contains(r#"fs-rpc = { version = "0.14.4", registry = "freesynergy" } # the door"#),
        "{new}"
    );
    assert!(new.contains(r#"fs-kernel-types = "0.2.5""#), "{new}");
    assert!(
        new.contains(r#"fs-settings = { version = "0.15.1", registry = "freesynergy" }"#),
        "{new}"
    );
    assert!(
        new.contains("[dependencies.fs-objects]\nversion = \"0.5.1\"\nfeatures"),
        "{new}"
    );
    assert!(
        new.contains(r#"fs-rpc-extra = { version = "0.1.0""#),
        "a crate with the name as prefix is not touched"
    );
    assert!(
        new.contains("[package]\nname = \"fs-demo\"\nversion = \"0.1.0\""),
        "the package version is not a dependency"
    );
    assert_eq!(
        done.iter()
            .filter(|(_, o)| matches!(o, Outcome::Changed { .. }))
            .count(),
        4
    );
}

#[test]
fn a_minimum_is_never_lowered() {
    let (new, done) = edit(TOML, &asked());
    assert!(
        new.contains(r#"fs-kernel-interfaces = { version = "0.8.6""#),
        "0.8.6 stays when 0.8.5 is asked: {new}"
    );
    assert!(done
        .iter()
        .any(|(n, o)| n == "fs-kernel-interfaces" && matches!(o, Outcome::Kept { .. })));
    let (same, _) = edit(
        "[dependencies]\nfs-rpc = \"0.14.4\"\n",
        &set(&[("fs-rpc", "0.14")]),
    );
    assert_eq!(
        same, "[dependencies]\nfs-rpc = \"0.14.4\"\n",
        "0.14 is below 0.14.4"
    );
    let (up, _) = edit(
        "[dependencies]\nfs-rpc = \"^0.14.4\"\n",
        &set(&[("fs-rpc", "0.14.5")]),
    );
    assert_eq!(up, "[dependencies]\nfs-rpc = \"0.14.5\"\n");
}

fn tree(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("crates/a")).unwrap();
    fs::create_dir_all(d.join("target/x")).unwrap();
    fs::write(
        d.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/a\"]\n",
    )
    .unwrap();
    fs::write(d.join("crates/a/Cargo.toml"), TOML).unwrap();
    fs::write(d.join("target/x/Cargo.toml"), TOML).unwrap();
    d
}

fn args(dir: &std::path::Path, check: bool) -> PinDepsArgs {
    PinDepsArgs {
        dir: dir.to_path_buf(),
        set: vec!["fs-rpc=0.14.4".into(), "fs-kernel-types=0.2.5".into()],
        registry: None,
        old_registry: None,
        count_old: None,
        check,
    }
}

#[test]
fn check_writes_nothing_and_ends_red_then_a_run_writes_and_a_second_check_is_green() {
    let d = tree("pin-deps-run");
    assert_eq!(run(&args(&d, true)), 1);
    assert_eq!(
        fs::read_to_string(d.join("crates/a/Cargo.toml")).unwrap(),
        TOML
    );
    assert_eq!(run(&args(&d, false)), 0);
    assert!(fs::read_to_string(d.join("crates/a/Cargo.toml"))
        .unwrap()
        .contains("fs-rpc = { version = \"0.14.4\""));
    assert_eq!(
        fs::read_to_string(d.join("target/x/Cargo.toml")).unwrap(),
        TOML,
        "target/ is not touched"
    );
    assert_eq!(run(&args(&d, true)), 0, "nothing left to change");
}

#[test]
fn a_bad_pair_is_refused() {
    let d = tree("pin-deps-bad");
    let mut a = args(&d, false);
    a.set = vec!["fs-rpc".into()];
    assert_eq!(run(&a), 2);
    a.set = vec!["fs-rpc=latest".into()];
    assert_eq!(run(&a), 2);
}

const ALIASED: &str = r#"[dependencies]
fs-types = { package = "fs-kernel-types", version = "0.1.5", registry = "freesynergy" }
fs-interfaces = { version = "0.8.1", package = "fs-kernel-interfaces" }

[dependencies.fs-ob]
package = "fs-objects"
version = "0.2.1"
"#;

#[test]
fn an_aliased_dependency_is_found_by_its_package_name() {
    let (new, done) = edit(
        ALIASED,
        &set(&[
            ("fs-kernel-types", "0.2.5"),
            ("fs-kernel-interfaces", "0.8.6"),
            ("fs-objects", "0.5.1"),
        ]),
    );
    assert!(
        new.contains(r#"fs-types = { package = "fs-kernel-types", version = "0.2.5""#),
        "{new}"
    );
    assert!(
        new.contains(r#"fs-interfaces = { version = "0.8.6", package = "fs-kernel-interfaces" }"#),
        "{new}"
    );
    assert!(
        new.contains("package = \"fs-objects\"\nversion = \"0.5.1\""),
        "{new}"
    );
    assert_eq!(done.len(), 3);
}

#[test]
fn a_set_name_that_matched_no_line_is_reported_and_red_under_check() {
    let d = tree("pin-deps-unmatched");
    let mut a = args(&d, true);
    a.set = vec!["fs-rpc=0.14.4".into(), "fs-nothing=1.0.0".into()];
    assert_eq!(run(&a), 1, "fs-nothing matches no line anywhere");
    a.set = vec!["fs-rpc=0.14.4".into()];
    assert_eq!(run(&a), 1, "fs-rpc would change");
    assert_eq!(
        run(&PinDepsArgs {
            count_old: None,
            check: false,
            ..a.clone()
        }),
        0
    );
    assert_eq!(run(&a), 0, "everything named is found and up to date");
}
