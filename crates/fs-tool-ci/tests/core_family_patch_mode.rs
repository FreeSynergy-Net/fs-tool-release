//! Pattern: Arrange-Act-Assert (the family gate in patch mode: the step `Patch by sha` drops the tracked `Cargo.lock` of an `unreviewed/*` head that carries
//! `.fs/ci-patch.toml`; without the lock the gate is not judged there, with a lock it is judged as always, outside patch mode a missing lock stays an error).

use std::fs;

use fs_tool_ci::core_family::{run_with, CoreFamilyArgs};

const LOCK: &str = "[[package]]\nname = \"fs-object-clock\"\nversion = \"0.1.0\"\n";

/// A kind repo with an old-family dependency (red when it is judged), with or without a lock.
fn repo(with_lock: bool) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let manifest = "[package]\nname = \"fs-object-clock\"\nversion = \"0.1.0\"\n[dependencies]\nchrono = \"0.4\"\n";
    fs::write(d.path().join("Cargo.toml"), manifest).unwrap();
    if with_lock {
        fs::write(d.path().join("Cargo.lock"), LOCK).unwrap();
    }
    d
}

const BRANCH: &str = "refs/heads/unreviewed/x";

fn rc(d: &tempfile::TempDir, patch_mode: bool) -> i32 {
    rc_on(d, patch_mode, BRANCH)
}

fn rc_on(d: &tempfile::TempDir, patch_mode: bool, git_ref: &str) -> i32 {
    run_with(
        &CoreFamilyArgs {
            repo: "fs-object-clock".into(),
            dir: d.path().into(),
        },
        patch_mode,
        git_ref,
    )
}

#[test]
fn p_01_patch_mode_without_a_lock_is_not_judged() {
    assert_eq!(rc(&repo(false), true), 0);
}

#[test]
fn p_02_patch_mode_with_a_lock_is_judged_as_always() {
    assert_eq!(
        rc(&repo(true), true),
        1,
        "the old-family dependency stays red"
    );
}

#[test]
fn p_03_outside_patch_mode_a_missing_lock_is_still_an_error_and_a_lock_is_judged() {
    assert_eq!(rc(&repo(false), false), 2, "no answer is no pass");
    assert_eq!(rc(&repo(true), false), 1);
}

#[test]
fn p_04_patch_mode_outside_an_unreviewed_branch_is_refused_whatever_the_lock() {
    for git_ref in [
        "refs/heads/main",
        "refs/tags/v1.0.0",
        "refs/heads/unreviewed",
        "refs/pull/1/merge",
        "",
    ] {
        assert_eq!(
            rc_on(&repo(false), true, git_ref),
            2,
            "no lock, ref {git_ref:?}"
        );
        assert_eq!(
            rc_on(&repo(true), true, git_ref),
            2,
            "lock, ref {git_ref:?}"
        );
    }
    assert_eq!(
        rc_on(&repo(false), false, "refs/heads/main"),
        2,
        "no patch mode, no lock: the old error stays"
    );
    assert_eq!(
        rc_on(&repo(true), false, "refs/heads/main"),
        1,
        "no patch mode, lock: judged"
    );
}
