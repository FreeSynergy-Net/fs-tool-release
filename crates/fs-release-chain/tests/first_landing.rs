//! Pattern: Arrange-Act-Assert (kit rows of the step `first-landing`: ONE action creates `main` at the rowed root and moves it to the rowed head; every refusal leaves the remote without a branch).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::approval::ROWS_KIND;
use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::{Note, Stop};
use fs_release_chain::steps::{FirstLanding, Frame, Step};
use landing::{ready_with, target, OURS};
use support::{git, run_json, World};

const TABLE: &str = "# Verdicts\n\n| repo | sha | verdict | read |\n|---|---|---|---|\n";

/// A world whose `main` is gone from the remote: the head is on `feat`, its ONE root is the old base commit. Returns (world, head, root).
fn fresh() -> (World, String, String) {
    let (w, head) = ready_with(false, false);
    git(
        &w.work(),
        &["push", "--quiet", "origin", "HEAD:refs/heads/feat"],
    );
    git(&w.origin(), &["update-ref", "-d", "refs/heads/main"]);
    let root = git(&w.work(), &["rev-list", "--max-parents=0", &head]);
    w.runs(
        OURS,
        &run_json(
            &head,
            &[
                (1, "check", "unreviewed/feat", "completed", "success"),
                (4, "lint", "unreviewed/feat", "completed", "success"),
            ],
        ),
    );
    (w, head, root)
}

fn rows(w: &World, head: &str, root: &str, create: &[&str]) {
    let mut lines = vec![TABLE.to_string()];
    for a in create {
        lines.push(format!("| fs-demo first landing ({a}) | {root} | YES to create main at exactly this sha | read |\n"));
    }
    let count = git(
        &w.work(),
        &["rev-list", "--count", &format!("{root}..{head}")],
    );
    lines.push(format!("| fs-demo land (advisor 3) | {head} ({count} commits on {root}) | YES to land ff on green CI at exactly this head, no tag | read |\n"));
    fs::write(w.root().join("verdict.md"), lines.concat()).unwrap();
}

fn go(w: &World, head: &str) -> Result<Note, Stop> {
    let mut t = target(w, head, true);
    t.run_id = None; // the rows kind has no run
    let runner = w.runner();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let mut ctx = Ctx::new(t, Reach::Public, Timing::standard(), &runner, &w.clock);
    ctx.verdict_kind = ROWS_KIND.to_string();
    // what the runner does before it runs a publishing step: the row check of the command (found by C15 on fs-galleries: no main on the remote, no TAG row)
    fs_release_chain::approval::verify_publish(&ctx, head, "first-landing")?;
    FirstLanding.run(&Frame {
        ctx: &ctx,
        ledger: &ledger,
        head,
    })
}

fn remote_main(w: &World) -> String {
    let o = std::process::Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", "refs/heads/main"])
        .current_dir(w.origin())
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn refused(r: Result<Note, Stop>, word: &str) {
    match r {
        Ok(n) => panic!("expected a refusal with {word}, got ok: {n:?}"),
        Err(e) => assert!(format!("{e:?}").contains(word), "{word} not in {e:?}"),
    }
}

#[test]
fn two_advisors_create_main_at_the_root_and_it_moves_to_the_rowed_head() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    go(&w, &head).unwrap();
    assert_eq!(
        remote_main(&w),
        head,
        "main rests at the head, never at the root"
    );
}

#[test]
fn one_advisor_only_creates_nothing() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3"]);
    refused(go(&w, &head), "create-main-rows");
    assert_eq!(remote_main(&w), "");
}

#[test]
fn rows_for_the_head_but_not_for_the_root_create_nothing() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &[]);
    // with the runner's row check in front, the uncovered ROOT is refused there already (the step would refuse the missing create-main rows next)
    refused(go(&w, &head), "approval-uncovered");
    assert_eq!(remote_main(&w), "");
}

#[test]
fn an_existing_main_is_not_a_first_landing() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    git(
        &w.work(),
        &[
            "push",
            "--quiet",
            "origin",
            &format!("{root}:refs/heads/main"),
        ],
    );
    refused(go(&w, &head), "not a first landing");
    assert_eq!(remote_main(&w), root, "main stays where it was");
}

#[test]
fn a_fork_is_never_admitted() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    fs::write(
        w.fake().join("repo-facts"),
        "4242 false true FreeSynergy-Net\n",
    )
    .unwrap();
    refused(go(&w, &head), "org-rule-repo");
    assert_eq!(remote_main(&w), "");
}

#[test]
fn a_red_ci_creates_nothing() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    w.runs(
        OURS,
        &run_json(
            &head,
            &[(1, "check", "unreviewed/feat", "completed", "failure")],
        ),
    );
    assert!(go(&w, &head).is_err());
    assert_eq!(remote_main(&w), "");
}

#[test]
fn a_main_without_a_ruleset_is_red_and_named() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    fs::write(w.fake().join("rules"), "deletion\n").unwrap();
    refused(go(&w, &head), "first-landing-ruleset");
    assert_eq!(
        remote_main(&w),
        "",
        "the ruleset is checked BEFORE the first push: nothing is pushed"
    );
}

/// An empty repo makes the first pushed branch the default: the head's OWN bundle branch at exactly the head is accepted, main is created and the default moves to main.
#[test]
fn the_default_branch_that_is_the_heads_own_bundle_branch_is_accepted_and_moves_to_main() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    git(
        &w.work(),
        &[
            "push",
            "--quiet",
            "origin",
            &format!("{head}:refs/heads/unreviewed/feat"),
        ],
    );
    fs::write(w.fake().join("default-branch"), "unreviewed/feat\n").unwrap();
    let note = go(&w, &head).expect("a first landing");
    assert!(format!("{note:?}").contains("created"), "{note:?}");
    assert_eq!(remote_main(&w), head);
    assert_eq!(
        fs::read_to_string(w.fake().join("default-branch"))
            .unwrap()
            .trim(),
        "main",
        "the default moved to main"
    );
}

/// Any other default branch that exists, or the bundle branch at another commit, is history of its own: not a first landing.
#[test]
fn another_default_branch_or_a_bundle_branch_at_another_commit_is_not_a_first_landing() {
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    git(
        &w.work(),
        &[
            "push",
            "--quiet",
            "origin",
            &format!("{root}:refs/heads/unreviewed/feat"),
        ],
    );
    fs::write(w.fake().join("default-branch"), "unreviewed/feat\n").unwrap();
    refused(go(&w, &head), "not a first landing");
}

/// Fail closed: the default branch is read again after the switch and must be `main`; a refused PATCH, a PATCH that changes nothing and a failed read all halt.
#[test]
fn a_refused_switch_a_switch_that_changes_nothing_and_a_failed_read_halt_the_step() {
    for marker in ["patch-refused", "patch-noop"] {
        let (w, head, root) = fresh();
        rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
        git(
            &w.work(),
            &[
                "push",
                "--quiet",
                "origin",
                &format!("{head}:refs/heads/unreviewed/feat"),
            ],
        );
        fs::write(w.fake().join("default-branch"), "unreviewed/feat\n").unwrap();
        fs::write(w.fake().join(marker), "").unwrap();
        refused(go(&w, &head), "first-landing-default");
    }
    let (w, head, root) = fresh();
    rows(&w, &head, &root, &["advisor 3", "advisor 4"]);
    fs::write(w.fake().join("default-read-fails"), "").unwrap();
    refused(go(&w, &head), "first-landing-facts");
}
