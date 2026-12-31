//! Pattern: Arrange-Act-Assert (kit rows of the named shape `registry-switch`: a frozen repo takes exactly the address change of our crate repository in the cargo config and the lock source lines; a switch plus a bumped version, or plus a changed `[patch]`, stays a pin).

use fs_release_chain::frozen_registry_switch::shipped;
use fs_release_chain::frozen_repos::{refusals, FileChange, FrozenRepo, Head, Reason};

const HEAD: Head = Head {
    sheet: false,
    manifest_left: true,
    lock_left: true,
};

fn entry() -> FrozenRepo {
    FrozenRepo {
        name: "fs-kernel-demo".into(),
        class: "kernel".into(),
        since: "2026-12-26".into(),
        value_switches: Vec::new(),
    }
}

fn change(path: &str, old: &str, new: &str) -> FileChange {
    FileChange {
        path: path.into(),
        old: Some(old.into()),
        new: Some(new.into()),
    }
}

fn lock(source: &str, version: &str) -> String {
    format!("[[package]]\nname = \"fs-rpc\"\nversion = \"{version}\"\nsource = \"{source}\"\nchecksum = \"aa\"\n")
}

fn texts() -> (String, String, String, String) {
    let s = shipped().expect("the shipped addresses parse");
    let old_src = format!("registry+{}", s.old);
    let new_src = format!("sparse+{}/", s.new);
    let old_cfg = format!("[registries.freesynergy]\nindex = \"{}\"\n", s.old);
    let new_cfg = format!("[registries.freesynergy]\nindex = \"{new_src}\"\n");
    (old_src, new_src, old_cfg, new_cfg)
}

#[test]
fn the_switch_of_the_config_and_the_lock_lands() {
    let (old_src, new_src, old_cfg, new_cfg) = texts();
    let changes = [
        change(".cargo/config.toml", &old_cfg, &new_cfg),
        change(
            "Cargo.lock",
            &lock(&old_src, "0.7.0"),
            &lock(&new_src, "0.7.0"),
        ),
    ];
    assert_eq!(refusals(&entry(), &changes, HEAD), Vec::<Reason>::new());
}

#[test]
fn a_switch_with_one_bumped_version_is_a_pin() {
    let (old_src, new_src, ..) = texts();
    let changes = [change(
        "Cargo.lock",
        &lock(&old_src, "0.7.0"),
        &lock(&new_src, "0.7.1"),
    )];
    assert_eq!(
        refusals(&entry(), &changes, HEAD),
        vec![Reason::Pin("Cargo.lock".into())]
    );
}

#[test]
fn a_config_switch_with_a_changed_patch_is_a_pin() {
    let (_, new_src, old_cfg, new_cfg) = texts();
    let _ = new_src;
    let with_patch = format!("{new_cfg}\n[patch.crates-io]\nserde = {{ path = \"../serde\" }}\n");
    let changes = [change(".cargo/config.toml", &old_cfg, &with_patch)];
    assert_eq!(
        refusals(&entry(), &changes, HEAD),
        vec![Reason::Pin(".cargo/config.toml".into())]
    );
}

#[test]
fn a_lock_changed_to_another_registry_is_a_pin() {
    let (old_src, ..) = texts();
    let changes = [change(
        "Cargo.lock",
        &lock(&old_src, "0.7.0"),
        &lock("sparse+https://evil.example/crates/", "0.7.0"),
    )];
    assert_eq!(
        refusals(&entry(), &changes, HEAD),
        vec![Reason::Pin("Cargo.lock".into())]
    );
}

#[test]
fn a_manifest_bump_next_to_the_switch_is_still_a_pin() {
    let (old_src, new_src, ..) = texts();
    let changes = [
        change(
            "Cargo.lock",
            &lock(&old_src, "0.7.0"),
            &lock(&new_src, "0.7.0"),
        ),
        change(
            "Cargo.toml",
            "[package]\nname = \"a\"\n[dependencies]\nfs-rpc = \"0.7.0\"\n",
            "[package]\nname = \"a\"\n[dependencies]\nfs-rpc = \"0.7.1\"\n",
        ),
    ];
    assert_eq!(
        refusals(&entry(), &changes, HEAD),
        vec![Reason::Pin("Cargo.toml".into())]
    );
}

#[test]
fn a_switch_in_a_nested_cargo_dir_or_lock_lands_and_a_new_file_does_not() {
    let (old_src, new_src, old_cfg, new_cfg) = texts();
    let nested = [
        change("sub/.cargo/config", &old_cfg, &new_cfg),
        change(
            "sub/Cargo.lock",
            &lock(&old_src, "0.7.0"),
            &lock(&new_src, "0.7.0"),
        ),
    ];
    assert_eq!(refusals(&entry(), &nested, HEAD), Vec::<Reason>::new());
    let added = [FileChange {
        path: ".cargo/config.toml".into(),
        old: None,
        new: Some(new_cfg),
    }];
    assert_eq!(
        refusals(&entry(), &added, HEAD),
        vec![Reason::Pin(".cargo/config.toml".into())]
    );
}

/// A lock whose dependency entries name the source too (`"fs-rpc 0.7.0 (<source>)"`, cargo writes it when a name has more than one version or source).
fn lock_with_dependency(source: &str, in_dependency: &str) -> String {
    format!(
        "{}\n[[package]]\nname = \"user\"\nversion = \"1.0.0\"\ndependencies = [\n \"fs-rpc 0.7.0 ({in_dependency})\",\n]\n",
        lock(source, "0.7.0")
    )
}

#[test]
fn the_switch_of_a_dependency_entry_lands_and_a_dependency_to_another_source_does_not() {
    let (old_src, new_src, old_cfg, new_cfg) = texts();
    let changes = [
        change(".cargo/config.toml", &old_cfg, &new_cfg),
        change(
            "Cargo.lock",
            &lock_with_dependency(&old_src, &old_src),
            &lock_with_dependency(&new_src, &new_src),
        ),
    ];
    assert_eq!(refusals(&entry(), &changes, HEAD), Vec::<Reason>::new());
    let other = [change(
        "Cargo.lock",
        &lock_with_dependency(&old_src, &old_src),
        &lock_with_dependency(&new_src, "registry+https://example.org/other"),
    )];
    assert_eq!(
        refusals(&entry(), &other, HEAD),
        vec![Reason::Pin("Cargo.lock".into())]
    );
}
