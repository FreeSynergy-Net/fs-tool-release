//! Several tags at ONE sha (a layer of per-crate tags): the look at the sha before the next tag does not wait for the still running runs of
//! the tags pushed before it when the same workflow already finished green on ANOTHER TAG at that sha (event push). The first tag of a
//! layer waits once. Musts M1-M4 of pair 2 (Advisor3 + Advisor4) and card K1.

use std::collections::BTreeSet;

use fs_release_chain::gh::Run;
use fs_release_chain::green::{judge, Gate, Input};
use fs_release_chain::outcome::Stop;

const HEAD: &str = "1111111111111111111111111111111111111111";
const TAG_A: &str = "fs-kernel-way-v0.15.0";
const TAG_B: &str = "fs-kernel-rpc-v0.15.0";
const TAG_C: &str = "fs-kernel-types-v0.2.6";

fn run(id: u64, workflow: &str, status: &str, conclusion: &str, branch: &str, event: &str) -> Run {
    Run {
        id,
        workflow: workflow.into(),
        status: status.into(),
        conclusion: conclusion.into(),
        head_sha: HEAD.into(),
        head_branch: branch.into(),
        event: event.into(),
    }
}

/// The look at the sha before tag C (the tag being judged); the tag refs of the repo are A and B (a branch named like a tag is none).
fn verdict(runs: &[Run]) -> Result<(), Stop> {
    let equal = BTreeSet::new();
    let tags: BTreeSet<String> = [TAG_A, TAG_B].iter().map(|t| (*t).to_string()).collect();
    let required = vec!["lint".to_string(), "check".to_string()];
    let input = Input {
        slug: "FreeSynergy-Net/x",
        head: HEAD,
        runs,
        tree_equal: &equal,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: None,
        families: &[],
        gate: Gate::Land,
        tags: &tags,
        own_tag: TAG_C,
    };
    judge(&input).map(|_| ())
}

fn branch_runs() -> Vec<Run> {
    vec![
        run(1, "lint", "completed", "success", "unreviewed/b", "push"),
        run(2, "check", "completed", "success", "unreviewed/b", "push"),
    ]
}

/// M4 row 1: only a green BRANCH run exists (a weaker profile): the running tag run still holds.
#[test]
fn a_green_branch_run_is_no_stand_in_for_a_running_tag_run() {
    let mut runs = branch_runs();
    runs.push(run(3, "check", "in_progress", "", TAG_A, "push"));
    let stop = verdict(&runs).expect_err("pending");
    assert!(matches!(stop, Stop::Halt { .. }), "{stop:?}");
}

/// M3 / M4 row 2: a green run of another tag started by `workflow_dispatch` is no stand-in (its inputs can switch the profile off).
#[test]
fn a_green_dispatch_run_of_a_tag_is_no_stand_in() {
    let mut runs = branch_runs();
    runs.push(run(
        3,
        "check",
        "completed",
        "success",
        TAG_A,
        "workflow_dispatch",
    ));
    runs.push(run(4, "check", "in_progress", "", TAG_B, "push"));
    let stop = verdict(&runs).expect_err("pending");
    assert!(matches!(stop, Stop::Halt { .. }), "{stop:?}");
}

/// M2 / M4 row 3: a branch whose name looks like a tag (not a tag ref of the repo) is never a stand-in.
#[test]
fn a_tag_looking_branch_is_never_a_stand_in() {
    let mut runs = branch_runs();
    runs.push(run(3, "check", "completed", "success", "x-v1.2", "push"));
    runs.push(run(4, "check", "in_progress", "", TAG_B, "push"));
    let stop = verdict(&runs).expect_err("pending");
    assert!(matches!(stop, Stop::Halt { .. }), "{stop:?}");
}

/// M1 / M4 row 4: tag A finished green (push), tag B is still running: the next tag does not wait for B.
#[test]
fn a_finished_green_push_run_of_another_tag_lets_the_next_tag_pass() {
    let mut runs = branch_runs();
    runs.push(run(3, "check", "completed", "success", TAG_A, "push"));
    runs.push(run(4, "check", "in_progress", "", TAG_B, "push"));
    runs.push(run(5, "lint", "queued", "", TAG_B, "push"));
    runs.push(run(6, "lint", "completed", "success", TAG_A, "push"));
    verdict(&runs).expect("the sha is green on tag A: the running runs of tag B do not hold tag C");
}

/// M4 row 5: a failed run of another tag blocks.
#[test]
fn a_failed_run_of_another_tag_blocks() {
    let mut runs = branch_runs();
    runs.push(run(3, "check", "completed", "success", TAG_A, "push"));
    runs.push(run(4, "check", "completed", "failure", TAG_B, "push"));
    let stop = verdict(&runs).expect_err("red");
    assert!(matches!(stop, Stop::Red { .. }));
}

/// K1: the run of the tag being judged (a retry of tag C) is never skipped.
#[test]
fn the_run_of_the_tag_being_judged_is_never_skipped() {
    let mut runs = branch_runs();
    runs.push(run(3, "check", "completed", "success", TAG_A, "push"));
    runs.push(run(4, "check", "in_progress", "", TAG_C, "push"));
    let stop = verdict(&runs).expect_err("pending");
    assert!(matches!(stop, Stop::Halt { .. }), "{stop:?}");
}
