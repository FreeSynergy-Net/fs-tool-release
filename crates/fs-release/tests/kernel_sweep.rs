//! `scripts/kernel-sweep.sh` and its workflow: a new place is named and not red, a repo that cannot be looked at is red.

#![cfg(unix)] // the sweep runs on a Linux runner only
mod pcode;

use std::fs;
use std::path::Path;
use std::process::Command;

use pcode::{git, tree};

const CHECKS: [&str; 6] = [
    "extends",
    "kit-run",
    "bare-primitive",
    "pattern-line",
    "one-decision-place",
    "decision-shape",
];

/// A clean stock (every check taken, no places) of one repo.
fn stock(repo: &str) -> String {
    let one = |c: &&str| {
        let head = [
            "[[entry]]\nrepo = \"",
            repo,
            "\"\nrepository_id = 7\ncheck = \"",
        ]
        .concat();
        [&head, *c, "\"\nplaces = []\n"].concat()
    };
    CHECKS.iter().map(one).collect()
}

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sweep(base: &Path, repo: &str) -> (i32, String) {
    let d = tree(&[("stock.toml", &stock(repo))]);
    let o = Command::new("bash")
        .arg(root().join("scripts/kernel-sweep.sh"))
        .arg(env!("CARGO_BIN_EXE_fs-release"))
        .arg(d.path().join("stock.toml"))
        .arg(d.path().join("work"))
        .env("SWEEP_BASE", base)
        .env("GITHUB_STEP_SUMMARY", d.path().join("summary.md"))
        .output()
        .unwrap();
    let summary = fs::read_to_string(d.path().join("summary.md")).unwrap_or_default();
    (o.status.code().unwrap(), summary)
}

#[test]
fn a_new_place_is_named_in_the_summary_and_not_red() {
    let base = tree(&[
        ("o/k/Cargo.toml", "[workspace]\nmembers = [\"c\"]\n"),
        ("o/k/c/Cargo.toml", "[package]\nname = \"c\"\n"),
        ("o/k/c/src/lib.rs", "//! no header word\n"),
    ]);
    let repo = base.path().join("o/k");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "k"]);
    let (rc, summary) = sweep(base.path(), "o/k");
    assert_eq!(rc, 0, "{summary}");
    assert!(
        summary.contains("NEW o/k pattern-line: c crate"),
        "{summary}"
    );
}

#[test]
fn a_repo_that_cannot_be_looked_at_is_red() {
    let base = tree(&[("empty", "")]);
    let (rc, summary) = sweep(base.path(), "o/gone");
    assert_eq!(rc, 1, "{summary}");
    assert!(summary.contains("NOT LOOKED AT o/gone"), "{summary}");
}

#[test]
fn the_workflow_only_reads_and_builds_only_this_repo() {
    let t = fs::read_to_string(root().join(".github/workflows/kernel-sweep.yml")).unwrap();
    assert!(t.contains("workflow_dispatch:") && t.contains("schedule:"));
    assert!(t.contains("permissions:\n  contents: read\n"));
    assert!(!t.contains("write"));
    assert_eq!(t.matches("cargo ").count(), 1);
    assert!(t.contains("scripts/kernel-sweep.sh target/debug/fs-release data/gate-stock.toml"));
}
