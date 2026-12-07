//! The self test of gate `doors` with the REAL central list: every entry is reported in the red crate, nothing in the green one, and no setting of a caller hides it.
//!
//! Pattern: none (test).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use fs_door_check::{check, CentralList, Options, Report};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("dir");
    for entry in std::fs::read_dir(from).expect("fixture") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            if entry.file_name() != "target" {
                copy(&entry.path(), &target);
            }
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// A fresh copy of the fixture (cargo writes a lock and a target into it).
fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    copy(&repo_root().join("tests/fixtures/doors-gate"), dir.path());
    dir
}

fn run(root: &Path, package: &str, conf: &Path) -> Result<Report, String> {
    check(&Options {
        root: root.to_owned(),
        conf: conf.to_owned(),
        repo: "fixture".into(),
        packages: vec![package.into()],
        locked: false,
    })
}

fn central() -> PathBuf {
    repo_root().join("configs/doors")
}

/// The paths the report is red about.
fn caught(report: &Report) -> BTreeSet<String> {
    report
        .lines
        .iter()
        .filter(|l| l.starts_with("doors RED: "))
        .filter_map(|l| l.split(" uses ").nth(1))
        .filter_map(|l| l.split(' ').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_listed_door_is_caught_whatever_the_caller_sets() {
    let dir = fixture();
    // the caller's own clippy.toml, a manifest that allows the lints, an own CLIPPY_CONF_DIR beside the crate: none of them counts
    std::fs::write(dir.path().join("clippy.toml"), "disallowed-methods = []\n")
        .expect("clippy.toml");
    std::fs::write(
        dir.path().join("red/clippy.toml"),
        "disallowed-methods = []\n",
    )
    .expect("clippy.toml");
    let manifest = dir.path().join("red/Cargo.toml");
    let text = std::fs::read_to_string(&manifest).expect("manifest");
    std::fs::write(&manifest, format!("{text}\n[lints.clippy]\ndisallowed_methods = \"allow\"\ndisallowed_fields = \"allow\"\n")).expect("lints");
    let report = run(dir.path(), "doors-red", &central()).expect("runs");
    let list = CentralList::read(&central().join("clippy.toml")).expect("list");
    assert_eq!(caught(&report), list.paths, "{:#?}", report.lines);
    assert!(report.red >= list.paths.len());
}

#[test]
fn the_door_is_green() {
    let dir = fixture();
    let report = run(dir.path(), "doors-green", &central()).expect("runs");
    assert_eq!(report.red, 0, "{:#?}", report.lines);
}

#[test]
fn a_mistyped_entry_is_red() {
    let dir = fixture();
    let conf = tempfile::tempdir().expect("conf");
    let text = std::fs::read_to_string(central().join("clippy.toml")).expect("list");
    std::fs::write(
        conf.path().join("clippy.toml"),
        text.replace(
            "fs_settings::Settings::save\"",
            "fs_settings::Settings::sve\"",
        ),
    )
    .expect("write");
    std::fs::write(conf.path().join("allow.toml"), "").expect("write");
    std::fs::copy(
        central().join("features.toml"),
        conf.path().join("features.toml"),
    )
    .expect("copy");
    let report = run(dir.path(), "doors-green", conf.path()).expect("runs");
    assert!(
        report
            .lines
            .iter()
            .any(|l| l.contains("Settings::sve does not resolve")),
        "{:#?}",
        report.lines
    );
    assert!(report.red > 0);
}

#[test]
fn a_cargo_config_that_switches_the_gate_off_is_refused() {
    for config in [
        "[build]\nrustflags = [\"--cap-lints\", \"allow\"]\n",
        "[env]\nCLIPPY_ARGS = { value = \"\", force = true }\n",
        "[env]\nCLIPPY_CONF_DIR = { value = \"/nonexistent\", force = true }\n",
    ] {
        let dir = fixture();
        std::fs::create_dir_all(dir.path().join(".cargo")).expect("dir");
        std::fs::write(dir.path().join(".cargo/config.toml"), config).expect("write");
        let error = run(dir.path(), "doors-red", &central()).expect_err("refused");
        assert!(error.contains("switch the gate off"), "{error}");
    }
}
