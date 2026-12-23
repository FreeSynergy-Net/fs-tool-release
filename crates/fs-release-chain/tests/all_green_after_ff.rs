//! After a fast-forward the runs of the head stand on its branch (R1: the exact sha is the proof): `green::judge` (split out of `all_green.rs` to keep files under 300 lines).

use std::collections::BTreeSet;

use fs_release_chain::gh::Run;
use fs_release_chain::green::{judge, Gate, Input};
use fs_release_chain::outcome::Stop;

const HEAD: &str = "f392239e0a7328973a396dea8cbc11a33af07481";

fn run(id: u64, workflow: &str, branch: &str) -> Run {
    Run {
        id,
        workflow: workflow.into(),
        status: "completed".into(),
        conclusion: "success".into(),
        head_sha: HEAD.into(),
        head_branch: branch.into(),
        event: "push".into(),
    }
}

/// CI load paper R1: after the fast-forward main has no run of its own; the runs of the EXACT sha on its branch are the proof, and the evidence names the branch.
#[test]
fn the_branch_runs_of_the_exact_sha_make_it_green_and_the_evidence_names_the_branch() {
    let runs = [
        run(1, "check", "unreviewed/x"),
        run(2, "windows", "unreviewed/x"),
    ];
    let required = ["check".to_string(), "windows".to_string()];
    let equal = BTreeSet::new();
    let input = Input {
        slug: "FreeSynergy-Net/fs-x",
        head: HEAD,
        runs: &runs,
        tree_equal: &equal,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: Some("main"),
        families: &[],
        gate: Gate::Land,
        tags: &BTreeSet::new(),
        own_tag: "",
    };
    let e = judge(&input).expect("green");
    assert!(e.block().contains("windows success sha"), "{}", e.block());
    assert!(e.block().contains("on unreviewed/x"), "{}", e.block());
}

/// A required workflow with no run at the exact sha is still `ci-missing`; a run of ANOTHER sha (even a tree-equal one) never counts here.
#[test]
fn a_missing_required_run_and_a_run_of_another_sha_stay_ci_missing() {
    let mut other = run(9, "windows", "unreviewed/x");
    other.head_sha = "0000000000000000000000000000000000000001".into();
    let runs = [run(1, "check", "unreviewed/x"), other];
    let required = ["check".to_string(), "windows".to_string()];
    let equal: BTreeSet<String> = ["0000000000000000000000000000000000000001".to_string()].into();
    let input = Input {
        slug: "FreeSynergy-Net/fs-x",
        head: HEAD,
        runs: &runs,
        tree_equal: &equal,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: Some("main"),
        families: &[],
        gate: Gate::Land,
        tags: &BTreeSet::new(),
        own_tag: "",
    };
    match judge(&input) {
        Err(Stop::Halt { reason, .. }) => assert_eq!(reason, "ci-missing"),
        other => panic!("{:?}", other.map(|_| ())),
    }
}

#[test]
fn main_runs_make_it_green() {
    let runs = [
        run(1, "check", "unreviewed/x"),
        run(3, "check", "main"),
        run(4, "windows", "main"),
    ];
    let required = ["check".to_string(), "windows".to_string()];
    let equal = BTreeSet::new();
    let input = Input {
        slug: "FreeSynergy-Net/fs-x",
        head: HEAD,
        runs: &runs,
        tree_equal: &equal,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: Some("main"),
        families: &[],
        gate: Gate::Land,
        tags: &BTreeSet::new(),
        own_tag: "",
    };
    assert!(judge(&input).is_ok());
}
