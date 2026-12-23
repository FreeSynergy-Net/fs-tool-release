//! Test of the row check of a FIRST landing: there is no `main` on the remote, so every commit of the head must be covered (the root by its create-main row, the rest by the land row range).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/rows.rs"]
mod rows;
mod support;

use rows::{commit, judge, main_sha, refusal, row, write};
use support::{git, World};

const YES: &str = "YES to land ff, no tag, on fully green CI at exactly this head";

/// A world whose branch has two commits on main: (world, base, head).
fn two() -> (World, String, String, String) {
    let w = World::new();
    let base = main_sha(&w);
    let first = w.head();
    let head = commit(&w, "second");
    (w, base, first, head)
}

#[test]
fn a_first_landing_has_no_main_so_every_commit_of_the_head_must_be_covered() {
    let (w, base, _, head) = two();
    git(&w.origin(), &["update-ref", "-d", "refs/heads/main"]);
    let root = row(
        "fs-demo",
        &base,
        &base,
        0,
        "YES to create main at exactly this sha",
    );
    let land = row("fs-demo", &head, &base, 2, YES);
    write(&w, &[root.clone(), land.clone()]);
    assert!(
        refusal(judge(&w, Some("merge-ff"), &[])).contains("main is not on the remote"),
        "a normal landing still needs a main"
    );
    let ok = judge(&w, Some("first-landing"), &[]);
    assert!(ok.is_ok(), "{ok:?}");
    // the root row alone leaves the two later commits open: refused, named
    write(&w, &[root]);
    let line = refusal(judge(&w, Some("first-landing"), &[]));
    assert!(
        line.starts_with("halt review") || line.contains("uncovered"),
        "{line}"
    );
    // the land row alone leaves the root open
    write(&w, &[land]);
    let line = refusal(judge(&w, Some("first-landing"), &[]));
    assert!(line.contains("approval-uncovered"), "{line}");
}
