//! After a fast-forward the runs of the head stand on other branches: the hint of `green::judge` (split out of `all_green.rs` to keep files under 300 lines).

use std::collections::BTreeSet;

use fs_release_chain::gh::Run;
use fs_release_chain::green::{judge, Input};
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

/// The C13 case: after the fast-forward only the BRANCH runs of the head exist; all-green-main must halt `ci-missing` and SAY that the runs are on another branch.
#[test]
fn ci_missing_names_the_runs_on_other_branches() {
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
    };
    match judge(&input) {
        Err(Stop::Halt { reason, needs }) => {
            assert_eq!(reason, "ci-missing");
            assert!(needs.contains("only on other branches"), "{needs}");
            assert!(needs.contains("#1 check on unreviewed/x"), "{needs}");
        }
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
    };
    assert!(judge(&input).is_ok());
}
