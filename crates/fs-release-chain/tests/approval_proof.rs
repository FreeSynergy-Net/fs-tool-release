//! Test of the approval by runner proof (no `.ok` files) and of `head-ff`: only a proof for exactly this commit counts.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::steps::{Frame, HeadFf, Step};
use fs_release_chain::{Ctx, Timing};
use fs_tool_sys::outcome::Outcome;
use support::flow::stopped_at;
use support::{git, World};

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

fn commit(w: &World, file: &str) {
    fs::write(w.work().join(file), "x\n").unwrap();
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", file]);
}

#[test]
fn a_ja_with_the_runner_proof_for_this_commit_passes_and_asks_the_checker() {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    let o = w.run_names(Reach::Local, &names(&["approval"]));
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    let log = fs::read_to_string(w.fake().join("approval-calls.log")).unwrap();
    assert!(
        log.contains(&format!("--sha {sha} --run-id run1 --runner-dir")),
        "{log}"
    );
    assert!(!o.line().contains("tree-equal"));
}

#[test]
fn a_handwritten_verdict_without_the_runner_proof_is_red() {
    let w = World::new();
    w.handwritten(&w.head());
    let o = w.run_names(Reach::Local, &names(&["approval"]));
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    assert!(o.line().contains("no runner proof"), "{}", o.line());
}

#[test]
fn a_proof_for_another_commit_does_not_cover_the_head() {
    let w = World::new();
    let old = w.head();
    w.approve(&old, "JA");
    commit(&w, "more");
    let o = w.run_names(Reach::Local, &names(&["approval"]));
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    // The verdict names the new head, but the runner only proved the old one.
    let new = w.head();
    fs::write(w.root().join("verdict.md"), format!("JA am {new}\nok\n")).unwrap();
    let o = w.run_names(Reach::Local, &names(&["approval"]));
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    assert!(o.line().contains("no runner proof"), "{}", o.line());
}

#[test]
fn the_same_tree_under_another_commit_is_green_and_reported() {
    let w = World::new();
    let old = w.head();
    w.approve(&old, "JA");
    git(
        &w.work(),
        &["commit", "--quiet", "--amend", "-m", "reworded"],
    );
    let new = w.head();
    assert_ne!(old, new);
    let o = w.run_names(Reach::Local, &names(&["approval"]));
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(
        o.line()
            .contains(&format!("tree-equal: {old} \u{2261} {new}")),
        "{}",
        o.line()
    );
}

#[test]
fn nein_and_a_missing_verdict_halt() {
    let w = World::new();
    assert_eq!(
        stopped_at(&w.run_names(Reach::Local, &names(&["approval"]))),
        "halt approval review"
    );
    w.approve(&w.head(), "NEIN");
    assert_eq!(
        stopped_at(&w.run_names(Reach::Local, &names(&["approval"]))),
        "halt approval review-no"
    );
}

fn head_ff(w: &World, head: Option<String>) -> Result<String, String> {
    head_ff_of(w, head, "FreeSynergy-Net/fs-demo")
}

fn head_ff_of(w: &World, head: Option<String>, slug: &str) -> Result<String, String> {
    let mut t = w.target();
    t.slug = slug.into();
    t.head = head;
    let runner = w.runner();
    let ctx = Ctx::new(t, Reach::Shared, Timing::standard(), &runner, &w.clock);
    let ledger = Ledger::new(&ctx.target.state_dir, &ctx.target.version);
    let sha = w.head();
    let f = Frame {
        ctx: &ctx,
        ledger: &ledger,
        head: &sha,
    };
    HeadFf.run(&f).map(|n| n.text).map_err(|e| format!("{e:?}"))
}

#[test]
fn head_ff_passes_when_clone_head_flag_and_verdict_agree_and_main_is_an_ancestor() {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    let text = head_ff(&w, Some(sha)).unwrap();
    assert!(text.contains("fast-forward"), "{text}");
}

#[test]
fn head_ff_is_red_for_a_wrong_head_flag_a_foreign_verdict_or_a_moved_main() {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    assert!(head_ff(&w, None).unwrap_err().contains("--head"));
    let other = "a".repeat(40);
    assert!(head_ff(&w, Some(other.clone()))
        .unwrap_err()
        .contains("head-mismatch"));
    w.approve(&other, "JA");
    assert!(head_ff(&w, Some(sha.clone()))
        .unwrap_err()
        .contains("verdict-mismatch"));
    w.approve(&sha, "JA");
    git(&w.work(), &["checkout", "--quiet", "main"]);
    commit(&w, "on-main");
    git(&w.work(), &["push", "--quiet", "origin", "main"]);
    git(&w.work(), &["checkout", "--quiet", "unreviewed/feat"]);
    let e = head_ff(&w, Some(sha)).unwrap_err();
    assert!(e.contains("not an ancestor"), "{e}");
}

#[test]
fn head_ff_refuses_the_dead_organisation_and_strangers() {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    for slug in ["FreeSynergy/fs-demo", "Org/fs-demo"] {
        let e = head_ff_of(&w, Some(sha.clone()), slug).unwrap_err();
        assert!(e.contains("owner check"), "{slug}: {e}");
    }
}
