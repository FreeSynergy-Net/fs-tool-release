//! Pattern: Arrange-Act-Assert (the step `version` and a `Cargo.lock` that holds two entries of the crate: the registry copy, which sorts first, and the workspace member without a `source` key: the member decides).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/scripted.rs"]
#[allow(dead_code)]
mod scripted;
mod support;

use std::fs;

use fs_release_chain::steps::Version;
use scripted::{run_step, Scripted};
use support::{git, World};

const CARGO: &str = "[package]\nname = \"fs-demo\"\nversion = \"0.0.6\"\n";
const LOG: &str = "# Changelog\n\n## [0.0.6] - 2026-12-24\n\n- x\n";

fn world_with_lock(lock: &str) -> World {
    let w = World::new();
    for (n, c) in [
        ("Cargo.toml", CARGO),
        ("Cargo.lock", lock),
        ("CHANGELOG.md", LOG),
    ] {
        fs::write(w.work().join(n), c).unwrap();
    }
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "version files"]);
    w
}

#[test]
fn the_workspace_member_wins_over_a_registry_copy_that_sorts_first() {
    let lock = "version = 4\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.5\"\nsource = \"registry+https://example.invalid/index\"\nchecksum = \"00\"\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.6\"\n";
    let w = world_with_lock(lock);
    let ok = run_step(&w, &Scripted::new(&w), &Version, "0.0.6");
    assert!(ok.is_ok(), "{ok:?}");
}

#[test]
fn a_lock_with_only_a_registry_copy_still_falls_back_to_the_first_entry() {
    let lock = "version = 4\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.6\"\nsource = \"registry+https://example.invalid/index\"\nchecksum = \"00\"\n";
    let w = world_with_lock(lock);
    assert!(run_step(&w, &Scripted::new(&w), &Version, "0.0.6").is_ok());
}

#[test]
fn a_wrong_member_version_is_still_red_with_a_matching_registry_copy_present() {
    let lock = "version = 4\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.6\"\nsource = \"registry+https://example.invalid/index\"\nchecksum = \"00\"\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.5\"\n";
    let w = world_with_lock(lock);
    assert!(run_step(&w, &Scripted::new(&w), &Version, "0.0.6").is_err());
}
