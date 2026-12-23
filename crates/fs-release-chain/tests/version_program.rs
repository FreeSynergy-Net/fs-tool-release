//! Pattern: Arrange-Act-Assert (the step `version` of a scaffold-only program repo: no Cargo, no root metainfo.xml, the version is `[program] version` of scaffold.toml and must equal the tag and the first CHANGELOG heading).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/scripted.rs"]
#[allow(dead_code)]
mod scripted;
mod support;

use std::fs;

use fs_release_chain::steps::Version;
use scripted::{red_line, run_step, Scripted};
use support::{git, World};

const CARGO: &str = "[package]\nname = \"fs-demo\"\nversion = \"0.0.9\"\n";

fn commit(w: &World, files: &[(&str, &str)]) {
    for (n, c) in files {
        fs::write(w.work().join(n), c).unwrap();
    }
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "version files"]);
}

// ---- version, program repo (no Cargo, no metainfo.xml: the version is `[program] version` of scaffold.toml) ----

const SCAFFOLD: &str = "schema = 2\n\n[program]\nname = \"tasks\"\nversion = \"0.0.23\"\n";

#[test]
fn a_scaffold_only_program_repo_takes_its_version_from_scaffold_toml() {
    let w = World::new();
    commit(
        &w,
        &[
            ("scaffold.toml", SCAFFOLD),
            ("CHANGELOG.md", "# Changelog\n\n## 0.0.23\n\n- x\n"),
        ],
    );
    let text = run_step(&w, &Scripted::new(&w), &Version, "0.0.23").unwrap();
    assert!(text.contains("program mode"), "{text}");
}

#[test]
fn a_scaffold_program_is_red_when_scaffold_or_the_changelog_differ_from_the_tag() {
    let w = World::new();
    commit(
        &w,
        &[
            ("scaffold.toml", SCAFFOLD),
            ("CHANGELOG.md", "# Changelog\n\n## 0.0.23\n"),
        ],
    );
    let r = Scripted::new(&w);
    let line = red_line(run_step(&w, &r, &Version, "0.0.24"));
    assert!(line.contains("scaffold.toml says 0.0.23"), "{line}");
    commit(&w, &[("CHANGELOG.md", "# Changelog\n\n## 0.0.22\n")]);
    let line = red_line(run_step(&w, &r, &Version, "0.0.23"));
    assert!(line.contains("first CHANGELOG heading is 0.0.22"), "{line}");
}

#[test]
fn a_scaffold_without_a_program_version_is_red() {
    let w = World::new();
    commit(
        &w,
        &[("scaffold.toml", "schema = 2\n[program]\nname = \"x\"\n")],
    );
    let line = red_line(run_step(&w, &Scripted::new(&w), &Version, "0.0.23"));
    assert!(line.contains("no [program] version"), "{line}");
}

#[test]
fn a_cargo_crate_beside_a_scaffold_still_uses_the_cargo_version() {
    let w = World::new();
    commit(&w, &[("Cargo.toml", CARGO), ("scaffold.toml", SCAFFOLD)]);
    assert!(run_step(&w, &Scripted::new(&w), &Version, "0.0.9").is_ok());
}

#[test]
fn a_program_repo_without_a_changelog_is_not_red() {
    let w = World::new();
    commit(&w, &[("scaffold.toml", SCAFFOLD)]);
    let text = run_step(&w, &Scripted::new(&w), &Version, "0.0.23").unwrap();
    assert!(text.contains("program mode"), "{text}");
}
