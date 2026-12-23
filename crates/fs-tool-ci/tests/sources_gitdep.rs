//! Pattern: none (test). Gate 2 `check-sources`: no git dependency on an own repo in a library, also none in build-dependencies; every mutant is red.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_tool_ci::sources::{Gate, Kind};
use support::sources::{manifest, of};

fn git(kind: Kind, body: &str) -> usize {
    of(&[("Cargo.toml", &manifest(body))], kind, Gate::GitDep).len()
}

const OWN: &str = "git = \"https://github.com/FreeSynergy-Net/fs-types\", tag = \"v0.0.8\"";

#[test]
fn registry_dependencies_are_green() {
    let n = git(Kind::Library, "[dependencies]\nfs-types = { version = \"0.1\", registry = \"freesynergy\" }\nserde = \"1\"");
    assert_eq!(n, 0);
}

#[test]
fn mutant_a_git_dependency_on_an_own_repo_is_red() {
    assert_eq!(
        git(
            Kind::Library,
            &format!("[dependencies]\nfs-types = {{ {OWN} }}")
        ),
        1
    );
}

#[test]
fn mutant_a_build_dependency_on_an_own_repo_is_red() {
    assert_eq!(
        git(
            Kind::Library,
            &format!("[build-dependencies]\ncapnp-compiler = {{ {OWN} }}")
        ),
        1
    );
}

#[test]
fn mutant_the_old_org_and_a_renamed_dependency_are_red() {
    let old = "[dependencies]\nfs-types = { git = \"https://github.com/FreeSynergy/fs-types\", rev = \"abc\" }";
    assert_eq!(git(Kind::Library, old), 1);
    let renamed = "[dependencies]\ntypes = { package = \"fs-types\", git = \"https://github.com/FreeSynergy-Net/fs-types\", tag = \"v1\" }";
    assert_eq!(git(Kind::Library, renamed), 1);
}

#[test]
fn mutant_a_target_and_a_workspace_dependency_are_red() {
    let t = format!("[target.'cfg(unix)'.dependencies]\nfs-types = {{ {OWN} }}");
    assert_eq!(git(Kind::Library, &t), 1);
    let w = format!("[workspace.dependencies]\nfs-types = {{ {OWN} }}");
    assert_eq!(git(Kind::Library, &w), 1);
}

#[test]
fn a_program_a_dev_dependency_a_foreign_git_and_the_blinc_fork_are_not_this_gate() {
    assert_eq!(
        git(
            Kind::Program,
            &format!("[dependencies]\nfs-types = {{ {OWN} }}")
        ),
        0
    );
    assert_eq!(
        git(
            Kind::Library,
            &format!("[dev-dependencies]\nfs-types = {{ {OWN} }}")
        ),
        0
    );
    assert_eq!(
        git(
            Kind::Library,
            "[dependencies]\nfoo = { git = \"https://github.com/other/foo\", tag = \"v1\" }"
        ),
        0
    );
    let blinc = "[dependencies]\nblinc_core = { git = \"https://github.com/FreeSynergy-Net/Blinc\", tag = \"v1\" }";
    assert_eq!(git(Kind::Library, blinc), 0);
}

#[test]
fn a_manifest_in_a_member_folder_is_found() {
    let ws = "[workspace]\nmembers = [\"crates/a\"]\n";
    let a = manifest(&format!("[dependencies]\nfs-types = {{ {OWN} }}"));
    let f = of(
        &[("Cargo.toml", ws), ("crates/a/Cargo.toml", &a)],
        Kind::Library,
        Gate::GitDep,
    );
    assert_eq!(f.len(), 1);
    assert!(f[0].file.contains("crates/a/Cargo.toml"), "{f:?}");
}
