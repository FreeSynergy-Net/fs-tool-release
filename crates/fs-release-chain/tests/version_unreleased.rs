//! Pattern: Arrange-Act-Assert (the step `version` and a Keep-a-Changelog `## Unreleased` on top: an EMPTY one is skipped, one that still holds lines is refused, never skipped silently).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/scripted.rs"]
#[allow(dead_code)]
mod scripted;
mod support;

use std::fs;

use fs_release_chain::steps::Version;
use scripted::{red_line, run_step, Scripted};
use support::{git, World};

const LOCK: &str = "version = 4\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.9\"\n";
const CARGO: &str = "[package]\nname = \"fs-demo\"\nversion = \"0.0.9\"\n";

fn world_with(log: &str) -> World {
    let w = World::new();
    for (n, c) in [
        ("Cargo.toml", CARGO),
        ("Cargo.lock", LOCK),
        ("CHANGELOG.md", log),
    ] {
        fs::write(w.work().join(n), c).unwrap();
    }
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "version files"]);
    w
}

#[test]
fn an_empty_unreleased_heading_on_top_is_skipped() {
    let w = world_with("# Changelog\n\n## Unreleased\n\n## [0.0.9] - 2026-12-01\n\n- x\n");
    let ok = run_step(&w, &Scripted::new(&w), &Version, "0.0.9");
    assert!(ok.is_ok(), "{ok:?}");
    let w = world_with("# Changelog\n\n## [Unreleased]\n\n\n## 0.0.9\n");
    assert!(run_step(&w, &Scripted::new(&w), &Version, "0.0.9").is_ok());
}

#[test]
fn an_unreleased_heading_that_still_holds_lines_is_refused() {
    let w = world_with(
        "# Changelog\n\n## Unreleased\n\n- not released yet\n\n## [0.0.9] - 2026-12-01\n",
    );
    let line = red_line(run_step(&w, &Scripted::new(&w), &Version, "0.0.9"));
    assert!(line.contains("Unreleased"), "{line}");
}

#[test]
fn only_the_unreleased_heading_is_skipped_never_another_version() {
    let w = world_with("# Changelog\n\n## Unreleased\n\n## [0.0.8]\n\n## [0.0.9]\n");
    let line = red_line(run_step(&w, &Scripted::new(&w), &Version, "0.0.9"));
    assert!(line.contains("0.0.8"), "{line}");
}
