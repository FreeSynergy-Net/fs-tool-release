//! Guards of the landing chains after the review: `all-green-main` looks at main, `merge-ff` judges like `all-green`, the
//! runner folder is fixed, `step tag` cannot skip the first-tag guard, ids are the command names, `gh` is asked per commit.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;
use std::process::Command;

use fs_release_chain::approval::RUNNER_DIR;
use fs_release_chain::chain::Chain;
use fs_release_chain::meta::Reach;
use fs_release_chain::runner;
use fs_tool_sys::outcome::Outcome;
use landing::{chain_file, ready, ready_with, run, target, OURS};
use support::flow::stopped_at;
use support::runs::run_json_events as fs_release_chain_runs;
use support::{git, run_json};

#[test]
fn all_green_main_takes_the_branch_runs_of_the_exact_sha_and_names_the_branch_in_the_proof() {
    // CI load paper R1: no run on main after the fast-forward; the green runs of the same sha on its branch are the proof.
    let (w, sha) = ready_with(true, false);
    let (o, ledger) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(ledger
        .entries()
        .iter()
        .any(|e| e.step == "all-green-main" && e.result == "ok"));
    let block = fs_release_chain::evidence::block(&ledger).unwrap();
    assert!(block.contains("all-green-main (main) GREEN"), "{block}");
    assert!(block.contains(" on unreviewed/feat"), "{block}");
}

#[test]
fn a_run_of_another_sha_never_counts_for_main_whatever_its_branch() {
    let (w, sha) = ready_with(true, false);
    // The only runs of the profile's workflows belong to a different commit.
    let rows = [
        (1, "check", "unreviewed/feat", "completed", "success"),
        (4, "lint", "unreviewed/feat", "completed", "success"),
    ];
    w.runs(
        OURS,
        &run_json("0000000000000000000000000000000000000001", &rows),
    );
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(
        !matches!(o, Outcome::Done { .. }),
        "another sha was taken as proof: {}",
        o.line()
    );
}

#[test]
fn a_workflow_dispatch_run_of_the_sha_is_never_landing_evidence() {
    // Advisor3 M1: a dispatch run can carry inputs that switch gates off; only push runs count for the check of main.
    let (w, sha) = ready_with(true, false);
    let rows = [
        (
            1,
            "check",
            "feat",
            "workflow_dispatch",
            "completed",
            "success",
        ),
        (
            4,
            "lint",
            "feat",
            "workflow_dispatch",
            "completed",
            "success",
        ),
    ];
    w.runs(OURS, &fs_release_chain_runs(&sha, &rows));
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert_eq!(
        stopped_at(&o),
        "halt all-green-main ci-missing",
        "{}",
        o.line()
    );
}

#[test]
fn a_branch_run_with_a_cancelled_or_failed_job_does_not_count_and_a_skipped_job_does() {
    let (w, sha) = ready_with(true, false);
    // the fake gh answers the job count of run 1 from a file
    fs::write(w.fake().join("jobs-1.txt"), "1\n").unwrap();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(
        !matches!(o, Outcome::Done { .. }) && o.line().contains("neither success nor skipped"),
        "{}",
        o.line()
    );
    let (w, sha) = ready_with(true, false);
    fs::write(w.fake().join("jobs-1.txt"), "0\n").unwrap();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

#[test]
fn a_push_run_of_a_branch_that_runs_no_land_set_is_not_evidence() {
    // Advisor4 K1: only `unreviewed/**` (and main) pushes run picture, platform and security; a run on `local/main` or `c1/x` is quick only.
    let (w, sha) = ready_with(true, false);
    let rows = [
        (1, "check", "local/main", "completed", "success"),
        (4, "lint", "c1/x", "completed", "success"),
    ];
    w.runs(OURS, &run_json(&sha, &rows));
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert_eq!(
        stopped_at(&o),
        "halt all-green-main ci-missing",
        "{}",
        o.line()
    );
}

#[test]
fn a_repo_without_release_toml_goes_through_the_whole_ff_chain_and_skipped_is_never_green() {
    let (w, sha) = ready_with(false, true);
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(
        matches!(o, Outcome::Done { .. }),
        "standard rule without a profile: {}",
        o.line()
    );
    let (w, sha) = ready_with(false, true);
    let rows = [
        (1, "check", "unreviewed/feat", "completed", "success"),
        (4, "lint", "unreviewed/feat", "completed", "skipped"),
    ];
    w.runs(OURS, &run_json(&sha, &rows));
    let t = target(&w, &sha, true);
    let ledger = fs_release_chain::ledger::Ledger::new(&t.state_dir, &t.version);
    let runner = w.runner();
    let ctx = fs_release_chain::Ctx::new(
        t,
        Reach::Public,
        fs_release_chain::Timing::standard(),
        &runner,
        &w.clock,
    );
    let o = runner::execute(&ctx, &ledger, &["merge-ff".to_string()]);
    assert_eq!(
        stopped_at(&o),
        "red merge-ff",
        "skipped is not green at merge-ff itself: {}",
        o.line()
    );
    assert_ne!(git(&w.origin(), &["rev-parse", "main"]), sha);
}

#[test]
fn the_runner_folder_has_no_command_line_option() {
    assert_eq!(RUNNER_DIR, "/srv/FreeSynergy/.scratch/api-runner");
    let o = Command::new(env!("CARGO_BIN_EXE_fs-release-chain"))
        .args(["ff", "--version", "0.0.9", "--runner-dir", "/tmp/mine"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "clap must refuse the option");
}

#[test]
fn step_tag_alone_cannot_skip_the_first_tag_guard() {
    let (w, sha) = ready();
    let (o, _) = run(&w, target(&w, &sha, false), Reach::Public, "ff");
    assert!(matches!(o, Outcome::Done { .. }));
    let t = target(&w, &sha, false);
    let ledger = fs_release_chain::ledger::Ledger::new(&t.state_dir, &t.version);
    let runner = w.runner();
    let ctx = fs_release_chain::Ctx::new(
        t,
        Reach::Public,
        fs_release_chain::Timing::standard(),
        &runner,
        &w.clock,
    );
    let o = runner::execute(&ctx, &ledger, &["tag".to_string()]);
    assert_eq!(stopped_at(&o), "halt tag first-tag", "{}", o.line());
    assert_eq!(git(&w.origin(), &["tag", "-l"]), "");
}

#[test]
fn an_id_that_is_not_the_command_name_is_refused() {
    for (file, from, to) in [
        (
            "ff",
            "id: merge-ff,       call: fs.merge-ff",
            "id: gates,          call: fs.merge-ff",
        ),
        (
            "ff",
            "id: all-green,      call: fs.all-green,",
            "id: bump,           call: fs.all-green,",
        ),
    ] {
        let text = fs::read_to_string(chain_file(file)).unwrap();
        assert!(text.contains(from), "{from}");
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("m.yaml");
        fs::write(&p, text.replacen(from, to, 1)).unwrap();
        assert!(Chain::load(&p)
            .unwrap_err()
            .contains("must be the command name"));
    }
}

#[test]
fn gh_is_asked_for_the_commit_with_a_high_limit() {
    let (w, sha) = ready();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    assert!(matches!(o, Outcome::Done { .. }));
    assert!(w.calls().lines().any(|l| l.contains("run list")
        && l.contains(&format!("--commit {sha}"))
        && l.contains("--limit 200")));
}
