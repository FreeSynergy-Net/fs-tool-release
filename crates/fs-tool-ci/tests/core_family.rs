//! Pattern: Arrange-Act-Assert (the family gate: a repo of the new core holds no `fs-kernel-*` and no `fs-lib-*` crate in any manifest table or in the lock; other repos are not judged).

use std::fs;

use fs_tool_ci::core_family::{findings, run, CoreFamilyArgs, Data};

fn repo(manifest: &str, lock: Option<&str>) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("Cargo.toml"), manifest).unwrap();
    if let Some(l) = lock {
        fs::write(d.path().join("Cargo.lock"), l).unwrap();
    }
    d
}

fn args(repo: &str, d: &tempfile::TempDir) -> CoreFamilyArgs {
    CoreFamilyArgs {
        repo: repo.into(),
        dir: d.path().into(),
    }
}

const PKG: &str = "[package]\nname = \"fs-core-types\"\nversion = \"0.1.0\"\n";
const CLEAN: &str =
    "[package]\nname = \"fs-core-types\"\nversion = \"0.1.0\"\n[dependencies]\nserde = \"1\"\n";

#[test]
fn a_clean_core_repo_is_green() {
    let d = repo(
        CLEAN,
        Some("[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n"),
    );
    assert_eq!(run(&args("fs-core-types", &d)), 0);
}

#[test]
fn every_dependency_table_and_a_rename_are_judged() {
    for table in [
        "dependencies",
        "dev-dependencies",
        "build-dependencies",
        "workspace.dependencies",
        "target.'cfg(unix)'.dependencies",
    ] {
        let d = repo(
            &format!("{PKG}[{table}]\nfs-kernel-types = \"0.2\"\n"),
            None,
        );
        assert_eq!(run(&args("fs-core-os", &d)), 1, "{table}");
    }
    let renamed = repo(
        &format!(
            "{PKG}[dependencies]\ntypes = {{ package = \"fs-lib-formats\", version = \"0.1\" }}\n"
        ),
        None,
    );
    assert_eq!(
        run(&args("fs-engine-blinc", &renamed)),
        1,
        "a rename does not hide the package"
    );
}

#[test]
fn a_denied_package_name_and_a_locked_transitive_one_are_red() {
    let named = repo(
        "[package]\nname = \"fs-lib-x\"\nversion = \"0.1.0\"\n",
        None,
    );
    assert_eq!(run(&args("fs-core-host", &named)), 1);
    let locked = repo(CLEAN, Some("[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"fs-kernel-rpc\"\nversion = \"0.9.0\"\n"));
    let found = findings(&Data::shipped().unwrap(), locked.path()).unwrap();
    assert_eq!(found, vec!["Cargo.lock: fs-kernel-rpc".to_string()]);
}

#[test]
fn other_repos_are_not_judged_and_a_broken_manifest_is_no_pass() {
    let d = repo(
        &format!("{PKG}[dependencies]\nfs-kernel-types = \"0.2\"\n"),
        None,
    );
    assert_eq!(
        run(&args("fs-module-task", &d)),
        0,
        "the old families may use their own"
    );
    let broken = repo("not toml [", None);
    assert_eq!(run(&args("fs-core-types", &broken)), 2);
}

#[test]
fn the_shipped_data_names_the_new_families_and_the_old_ones() {
    let d = Data::shipped().unwrap();
    assert!(
        d.applies("fs-core-format") && d.applies("fs-engine-bevy") && !d.applies("fs-kernel-types")
    );
    assert_eq!(
        d.deny_crate_prefixes,
        vec!["fs-kernel-".to_string(), "fs-lib-".to_string()]
    );
}
