//! Red corpus of the floor gate, lock and manifest rules: one test per rule.

mod support;

use std::fs;

use fs_tool_floor_check::check;
use support::{dep_manifest, findings, lock_with, tree, NONE};

#[test]
fn lock_below_is_red() {
    let f = findings(
        Some(&lock_with(&[("fs-kernel-interfaces", "0.10.2")])),
        None,
    );
    assert_eq!(
        f,
        ["floor: Cargo.lock: fs-kernel-interfaces 0.10.2 is below 0.10.3 (fix 0.10.3)"]
    );
}

#[test]
fn lock_at_floor_is_green() {
    assert_eq!(
        findings(
            Some(&lock_with(&[("fs-kernel-interfaces", "0.10.3")])),
            None
        ),
        NONE
    );
}

#[test]
fn lock_older_line_is_red() {
    assert_eq!(
        findings(Some(&lock_with(&[("fs-kernel-interfaces", "0.9.9")])), None).len(),
        1
    );
}

#[test]
fn lock_two_versions_one_below_is_red() {
    let f = findings(
        Some(&lock_with(&[
            ("fs-kernel-interfaces", "0.10.4"),
            ("fs-kernel-interfaces", "0.9.0"),
        ])),
        None,
    );
    assert_eq!(f.len(), 1);
    assert!(f[0].contains("0.9.0"));
}

#[test]
fn lock_prerelease_of_floor_is_red() {
    assert_eq!(
        findings(
            Some(&lock_with(&[("fs-kernel-interfaces", "0.10.3-next.1")])),
            None
        )
        .len(),
        1
    );
}

#[test]
fn lock_other_crate_is_green() {
    assert_eq!(
        findings(
            Some(&lock_with(&[("fs-other", "0.0.1"), ("serde", "1.0.0")])),
            None
        ),
        NONE
    );
}

fn manifest_findings(section: &str, spec: &str) -> Vec<String> {
    findings(None, Some(&dep_manifest(section, spec)))
}

#[test]
fn manifest_exact_low_is_red() {
    let f = manifest_findings("dependencies", "fs-kernel-interfaces = \"0.10.1\"");
    assert_eq!(
        f,
        ["floor: Cargo.toml: fs-kernel-interfaces 0.10.1 is below 0.10.3 (fix 0.10.3)"]
    );
}

#[test]
fn manifest_at_floor_is_green() {
    assert_eq!(
        manifest_findings("dependencies", "fs-kernel-interfaces = \"0.10.3\""),
        NONE
    );
}

#[test]
fn manifest_caret_low_is_red() {
    assert_eq!(
        manifest_findings("dependencies", "fs-kernel-interfaces = \"^0.10.1\"").len(),
        1
    );
}

#[test]
fn manifest_open_range_is_red() {
    let f = manifest_findings("dependencies", "fs-kernel-interfaces = \">=0.9\"");
    assert!(f[0].contains("0.9.0 is below"));
}

#[test]
fn manifest_short_requirement_is_red() {
    assert!(
        manifest_findings("dependencies", "fs-kernel-interfaces = \"0.7\"")[0]
            .contains("0.7.0 is below")
    );
}

#[test]
fn manifest_table_with_version_is_red() {
    assert_eq!(
        manifest_findings(
            "dev-dependencies",
            "fs-kernel-interfaces = { version = \"0.9\", features = [\"a\"] }"
        )
        .len(),
        1
    );
}

#[test]
fn manifest_build_dependency_is_red() {
    assert_eq!(
        manifest_findings("build-dependencies", "fs-kernel-interfaces = \"0.8\"").len(),
        1
    );
}

#[test]
fn manifest_workspace_dependency_is_red() {
    assert_eq!(
        manifest_findings("workspace.dependencies", "fs-kernel-interfaces = \"0.9\"").len(),
        1
    );
}

#[test]
fn manifest_target_dependency_is_red() {
    assert_eq!(
        manifest_findings(
            "target.'cfg(unix)'.dependencies",
            "fs-kernel-interfaces = \"0.9\""
        )
        .len(),
        1
    );
}

#[test]
fn manifest_renamed_dependency_is_red() {
    let f = manifest_findings(
        "dependencies",
        "iface = { package = \"fs-kernel-interfaces\", version = \"0.9\" }",
    );
    assert_eq!(f.len(), 1);
}

#[test]
fn manifest_path_dependency_is_green() {
    assert_eq!(
        manifest_findings("dependencies", "fs-kernel-interfaces = { path = \"../x\" }"),
        NONE
    );
}

#[test]
fn manifest_workspace_inherited_is_green() {
    assert_eq!(
        manifest_findings(
            "dependencies",
            "fs-kernel-interfaces = { workspace = true }"
        ),
        NONE
    );
}

#[test]
fn manifest_other_crate_is_green() {
    assert_eq!(manifest_findings("dependencies", "serde = \"0.1\""), NONE);
}

#[test]
fn manifest_in_subfolder_is_read_and_target_is_skipped() {
    let (dir, data) = tree(None, None);
    let sub = dir.join("crates/a");
    fs::create_dir_all(&sub).unwrap();
    fs::write(
        sub.join("Cargo.toml"),
        dep_manifest("dependencies", "fs-kernel-interfaces = \"0.9\""),
    )
    .unwrap();
    let skipped = dir.join("target/debug");
    fs::create_dir_all(&skipped).unwrap();
    fs::write(
        skipped.join("Cargo.toml"),
        dep_manifest("dependencies", "fs-kernel-interfaces = \"0.9\""),
    )
    .unwrap();
    let f = check(&dir, &data, None).unwrap().findings;
    assert_eq!(f.len(), 1);
    assert!(
        f[0].starts_with("floor: crates/a/Cargo.toml:") || f[0].starts_with("floor: crates\\a")
    );
}

#[test]
fn unparseable_manifest_is_not_run() {
    let (dir, data) = tree(None, Some("this is not toml ["));
    assert!(check(&dir, &data, None).is_err());
}
