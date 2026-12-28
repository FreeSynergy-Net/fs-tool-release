//! Pattern: none (test). Gate 1 `check-sources`: one version and one source per own crate, the source is the registry `freesynergy`; every mutant is red.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_tool_ci::sources::{Gate, Kind};
use support::sources::{git_src, lock, of, CRATES_IO, REG};

fn red(pkgs: &[(&str, &str, &str)]) -> Vec<String> {
    of(&[("Cargo.lock", &lock(pkgs))], Kind::Program, Gate::Lock)
        .into_iter()
        .map(|f| f.message)
        .collect()
}

#[test]
fn own_crates_from_the_registry_in_one_version_are_green() {
    let g = red(&[
        ("fs-types", "0.1.2", REG),
        ("fs-objects", "0.1.0", REG),
        ("serde", "1.0.0", CRATES_IO),
    ]);
    assert!(g.is_empty(), "{g:?}");
}

#[test]
fn mutant_an_own_crate_from_git_is_red() {
    let g = red(&[("fs-types", "0.0.8", &git_src("fs-types"))]);
    assert!(
        g.iter().any(|m| m.contains("not from the registry")),
        "{g:?}"
    );
}

#[test]
fn mutant_two_versions_of_one_own_crate_are_red() {
    let g = red(&[("fs-types", "0.1.0", REG), ("fs-types", "0.2.0", REG)]);
    assert!(g.iter().any(|m| m.contains("2 versions")), "{g:?}");
}

#[test]
fn mutant_two_sources_of_one_own_crate_are_red() {
    let g = red(&[
        ("fs-types", "0.1.0", REG),
        ("fs-types", "0.1.0", &git_src("fs-types")),
    ]);
    assert!(g.iter().any(|m| m.contains("2 sources")), "{g:?}");
}

#[test]
fn mutant_a_registry_that_is_not_ours_is_red() {
    let g = red(&[(
        "fs-types",
        "0.1.0",
        "registry+https://github.com/someone/fs-crates",
    )]);
    assert!(
        g.iter().any(|m| m.contains("not from the registry")),
        "{g:?}"
    );
}

#[test]
fn mutant_a_crate_of_an_own_repo_under_another_name_is_red() {
    let g = red(&[("capnp-compiler", "0.2.3", &git_src("fs-capnpc"))]);
    assert!(!g.is_empty(), "{g:?}");
}

#[test]
fn foreign_crates_in_two_versions_and_the_blinc_fork_are_not_this_gate() {
    let g = red(&[
        ("syn", "1.0.0", CRATES_IO),
        ("syn", "2.0.0", CRATES_IO),
        ("blinc_core", "0.6.0", &git_src("Blinc")),
    ]);
    assert!(g.is_empty(), "{g:?}");
}

#[test]
fn mutant_a_lock_that_cannot_be_read_is_red() {
    let f = of(
        &[("Cargo.lock", "this is not a lock")],
        Kind::Program,
        Gate::Lock,
    );
    assert_eq!(f.len(), 1, "{f:?}");
}

#[test]
fn patch_mode_lets_an_org_git_source_pass_and_nothing_else() {
    // the one process of this test (nextest): the variable is set before the first read
    std::env::set_var("FS_CI_PATCH_MODE", "1");
    let org = "git+https://github.com/FreeSynergy-Net/fs-core-registry?rev=0123456789abcdef0123456789abcdef01234567#0123456789abcdef0123456789abcdef01234567";
    let g = red(&[("fs-core-value", "0.4.0", org)]);
    assert!(
        g.is_empty(),
        "an org git source passes in patch mode: {g:?}"
    );
    let foreign = "git+https://github.com/evil/fs-core-registry?rev=0123456789abcdef0123456789abcdef01234567#0123456789abcdef0123456789abcdef01234567";
    // `fs-types` is on the allow list; a foreign URL alone does not make a crate own, so the name must
    let g = red(&[("fs-types", "0.4.0", foreign)]);
    assert!(
        g.iter().any(|m| m.contains("not from the registry")),
        "{g:?}"
    );
}

#[test]
fn without_patch_mode_an_org_git_source_is_red() {
    std::env::remove_var("FS_CI_PATCH_MODE");
    let org = "git+https://github.com/FreeSynergy-Net/fs-core-registry?rev=0123456789abcdef0123456789abcdef01234567#0123456789abcdef0123456789abcdef01234567";
    let g = red(&[("fs-core-value", "0.4.0", org)]);
    assert!(
        g.iter().any(|m| m.contains("not from the registry")),
        "{g:?}"
    );
}
