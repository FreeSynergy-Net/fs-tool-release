//! Pattern: none (test). The gate `pointers`: member text from the map, red on a hand edit, a missing member, a stray member, a missing glob; rows of other repos and unpublished rows are ignored.

use std::fs;
use std::path::Path;

use super::{check, write, Map};

const MAP: &str = r#"
[pointer]
registry = "freesynergy"
edition = "2021"
license = "MIT OR Apache-2.0"
repository = "https://github.com/FreeSynergy-Net/{repo}"
members_dir = "crates/pointers"

[[pair]]
repo = "fs-kernel-types"
old = "fs-types"
new = "fs-kernel-types"
published = true

[[pair]]
repo = "fs-kernel-types"
old = "fs-unpublished"
new = "fs-kernel-types-unpublished"

[[pair]]
repo = "fs-other"
old = "fs-elsewhere"
new = "fs-lib-elsewhere"
published = true
"#;

fn workspace(root: &Path) {
    fs::write(root.join("Cargo.toml"), "[workspace]\nresolver = \"2\"\nmembers = [\"crates/fs-types\"]\n\n[workspace.package]\nversion = \"0.1.11\"\n").unwrap();
    fs::create_dir_all(root.join("crates/fs-types")).unwrap();
    fs::write(root.join("crates/fs-types/Cargo.toml"), "[package]\nname = \"fs-kernel-types\"\nversion.workspace = true\n[features]\ndefault = []\nserde = []\n").unwrap();
}

fn red(root: &Path) -> Vec<String> {
    check(root, &Map::parse(MAP).unwrap(), "fs-kernel-types").unwrap()
}

fn none(v: &[String]) -> bool {
    v.is_empty()
}

fn written() -> tempfile::TempDir {
    let t = tempfile::tempdir().unwrap();
    workspace(t.path());
    write(t.path(), &Map::parse(MAP).unwrap(), "fs-kernel-types").unwrap();
    t
}

#[test]
fn the_written_member_is_green_and_has_the_expected_shape() {
    let t = written();
    assert!(none(&red(t.path())), "{:?}", red(t.path()));
    let c = fs::read_to_string(t.path().join("crates/pointers/fs-types/Cargo.toml")).unwrap();
    assert!(
        c.contains("generated - do not edit")
            && c.contains("name = \"fs-types\"")
            && c.contains("version.workspace = true")
    );
    assert!(c.contains("fs-kernel-types = { path = \"../../../crates/fs-types\", version = \"0.1.11\", registry = \"freesynergy\" }"), "{c}");
    assert!(
        c.contains("publish = [\"freesynergy\"]")
            && c.contains("serde = [\"fs-kernel-types/serde\"]")
            && !c.contains("default =")
    );
    let l = fs::read_to_string(t.path().join("crates/pointers/fs-types/src/lib.rs")).unwrap();
    assert!(l.contains("pub use fs_kernel_types::*;"));
    assert!(fs::read_to_string(t.path().join("Cargo.toml"))
        .unwrap()
        .contains("\"crates/pointers/*\""));
    // rows of other repos and unpublished rows write nothing
    assert!(
        !t.path().join("crates/pointers/fs-elsewhere").exists()
            && !t.path().join("crates/pointers/fs-unpublished").exists()
    );
}

#[test]
fn writing_twice_changes_nothing() {
    let t = written();
    let before = fs::read_to_string(t.path().join("Cargo.toml")).unwrap();
    write(t.path(), &Map::parse(MAP).unwrap(), "fs-kernel-types").unwrap();
    assert_eq!(
        before,
        fs::read_to_string(t.path().join("Cargo.toml")).unwrap()
    );
    assert_eq!(before.matches("crates/pointers/*").count(), 1);
}

#[test]
fn a_hand_edit_is_red() {
    let t = written();
    let p = t.path().join("crates/pointers/fs-types/src/lib.rs");
    fs::write(
        &p,
        format!("{}pub fn extra() {{}}\n", fs::read_to_string(&p).unwrap()),
    )
    .unwrap();
    assert_eq!(red(t.path()).len(), 1, "{:?}", red(t.path()));
}

#[test]
fn a_stale_workspace_version_is_red() {
    let t = written();
    let c = t.path().join("Cargo.toml");
    fs::write(
        &c,
        fs::read_to_string(&c).unwrap().replace("0.1.11", "0.1.12"),
    )
    .unwrap();
    assert!(!none(&red(t.path())));
}

#[test]
fn a_missing_member_and_a_stray_member_are_red() {
    let t = written();
    fs::remove_dir_all(t.path().join("crates/pointers/fs-types")).unwrap();
    assert!(red(t.path()).iter().any(|l| l.contains("missing")));
    fs::create_dir_all(t.path().join("crates/pointers/fs-stray")).unwrap();
    assert!(red(t.path()).iter().any(|l| l.contains("stray")));
}

#[test]
fn the_glob_must_be_in_the_workspace_members() {
    let t = written();
    workspace(t.path()); // root manifest back without the glob
    assert!(red(t.path()).iter().any(|l| l.contains("members")));
}

#[test]
fn a_repo_without_published_rows_is_green_and_writes_nothing() {
    let t = tempfile::tempdir().unwrap();
    workspace(t.path());
    let m = Map::parse(MAP).unwrap();
    assert!(none(&check(t.path(), &m, "fs-nothing").unwrap()));
    assert!(none(&write(t.path(), &m, "fs-nothing").unwrap()));
    assert!(!t.path().join("crates/pointers").exists());
}

#[test]
fn a_map_without_a_pointer_value_is_refused() {
    assert!(Map::parse(&MAP.replace("members_dir = \"crates/pointers\"\n", "")).is_err());
}
