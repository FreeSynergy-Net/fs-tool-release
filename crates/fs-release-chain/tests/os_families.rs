//! Item 82: landing and pinning wait for the FIRST OS family only; the tag waits for every family at exactly its own sha.
//! Kit rows F2-F5 and the user's per-family status (Advisor1 + Advisor3 floors, 22.12.2026).

use std::collections::BTreeSet;

use fs_release_chain::gh::Run;
use fs_release_chain::green::{judge, FamilyState, Gate, Input};
use fs_release_chain::outcome::Stop;
use fs_release_chain::profile::OsFamily;

const HEAD: &str = "1111111111111111111111111111111111111111";
const OTHER: &str = "2222222222222222222222222222222222222222";

fn run(id: u64, workflow: &str, status: &str, conclusion: &str, sha: &str) -> Run {
    Run {
        id,
        workflow: workflow.into(),
        status: status.into(),
        conclusion: conclusion.into(),
        head_sha: sha.into(),
        head_branch: "b".into(),
        event: "push".into(),
    }
}

fn families() -> Vec<OsFamily> {
    vec![
        OsFamily {
            name: "linux".into(),
            workflows: vec!["check".into()],
        },
        OsFamily {
            name: "windows".into(),
            workflows: vec!["windows".into()],
        },
    ]
}

fn verdict(
    runs: &[Run],
    gate: Gate,
    equal: &BTreeSet<String>,
) -> Result<Vec<(String, FamilyState)>, Stop> {
    let fam = families();
    let required = vec![
        "lint".to_string(),
        "check".to_string(),
        "windows".to_string(),
    ];
    let input = Input {
        slug: "FreeSynergy-Net/x",
        head: HEAD,
        runs,
        tree_equal: equal,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: None,
        families: &fam,
        gate,
        tags: &BTreeSet::new(),
        own_tag: "",
    };
    judge(&input).map(|e| e.families().to_vec())
}

fn set() -> BTreeSet<String> {
    BTreeSet::new()
}

fn base(windows: (&str, &str)) -> Vec<Run> {
    vec![
        run(1, "lint", "completed", "success", HEAD),
        run(2, "check", "completed", "success", HEAD),
        run(3, "windows", windows.0, windows.1, HEAD),
    ]
}

/// F4a: the first family green and a later leg still running: the land is allowed, and the status says so per family.
#[test]
fn a_running_later_leg_does_not_hold_the_land() {
    for status in ["in_progress", "queued"] {
        let got = verdict(&base((status, "")), Gate::Land, &set()).expect("lands");
        assert_eq!(
            got,
            [
                ("linux".into(), FamilyState::Green),
                ("windows".into(), FamilyState::Pending)
            ]
        );
    }
}

/// F2 + F4b: a later leg that already failed blocks the land.
#[test]
fn a_failed_later_leg_blocks_the_land() {
    let stop = verdict(&base(("completed", "failure")), Gate::Land, &set()).expect_err("refused");
    assert!(matches!(stop, Stop::Red { .. }));
}

/// F5: a later leg skipped or cancelled is refused at the land (the legs must run on every landed head).
#[test]
fn a_skipped_or_cancelled_later_leg_is_refused_at_the_land() {
    for conclusion in ["skipped", "cancelled", "neutral"] {
        let stop =
            verdict(&base(("completed", conclusion)), Gate::Land, &set()).expect_err(conclusion);
        assert!(matches!(stop, Stop::Red { .. }), "{conclusion}");
    }
}

/// F1: the FIRST family still running holds the land, whatever the later one says; so does any non-OS job.
#[test]
fn the_first_family_and_every_non_os_job_must_be_done_at_the_land() {
    let mut runs = base(("completed", "success"));
    runs[1] = run(2, "check", "in_progress", "", HEAD);
    assert!(matches!(
        verdict(&runs, Gate::Land, &set()),
        Err(Stop::Halt { .. })
    ));
    let mut runs = base(("in_progress", ""));
    runs[0] = run(1, "lint", "queued", "", HEAD);
    assert!(matches!(
        verdict(&runs, Gate::Land, &set()),
        Err(Stop::Halt { .. })
    ));
}

/// A later leg that has not started at all is `ci-missing`, never a pass (not run is never green).
#[test]
fn a_later_leg_with_no_run_is_missing() {
    let runs = vec![
        run(1, "lint", "completed", "success", HEAD),
        run(2, "check", "completed", "success", HEAD),
    ];
    assert!(matches!(
        verdict(&runs, Gate::Land, &set()),
        Err(Stop::Halt { .. })
    ));
}

/// F3 / F4c: the tag with one leg still running is refused; only every family green passes, with every family named.
#[test]
fn the_tag_needs_every_family_green() {
    assert!(matches!(
        verdict(&base(("in_progress", "")), Gate::Tag, &set()),
        Err(Stop::Halt { .. })
    ));
    let got = verdict(&base(("completed", "success")), Gate::Tag, &set()).expect("tags");
    assert_eq!(
        got,
        [
            ("linux".into(), FamilyState::Green),
            ("windows".into(), FamilyState::Green)
        ]
    );
}

/// F3: no green result carries over from another sha to a tag, not even a commit with the same tree.
#[test]
fn the_tag_takes_nothing_from_another_sha() {
    let mut runs = base(("in_progress", ""));
    runs.push(run(9, "windows", "completed", "success", OTHER));
    let equal: BTreeSet<String> = [OTHER.to_string()].into();
    assert!(matches!(
        verdict(&runs, Gate::Tag, &equal),
        Err(Stop::Halt { .. })
    ));
    // the land keeps its old rule: the run at the head itself ranks above a tree-equal one
    let got = verdict(&runs, Gate::Land, &equal).expect("lands");
    assert_eq!(got[1].1, FamilyState::Pending);
}

/// A profile without families judges as before: every run must be done and green.
#[test]
fn no_families_means_every_run_must_be_green() {
    let required = vec![
        "lint".to_string(),
        "check".to_string(),
        "windows".to_string(),
    ];
    let runs = base(("in_progress", ""));
    let none = set();
    let input = Input {
        slug: "FreeSynergy-Net/x",
        head: HEAD,
        runs: &runs,
        tree_equal: &none,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: None,
        families: &[],
        gate: Gate::Land,
        tags: &BTreeSet::new(),
        own_tag: "",
    };
    assert!(matches!(judge(&input), Err(Stop::Halt { .. })));
}

fn profile(text: &str) -> fs_release_chain::profile::Profile {
    toml::from_str(text).expect("a profile")
}

/// M1a: a family workflow that is not a required run is red, named (its missing run would never block).
#[test]
fn a_family_workflow_outside_required_is_red() {
    let p = profile(
        "required = [\"lint\"]\n[[os_families]]\nname = \"linux\"\nworkflows = [\"check\"]\n",
    );
    let Err(Stop::Red { line }) = p.check_families() else {
        panic!("red")
    };
    assert!(
        line.contains("check") && line.contains("linux") && line.contains("required"),
        "{line}"
    );
}

/// M1b: an empty first family is red (the land would wait for nothing).
#[test]
fn an_empty_first_family_is_red() {
    let p = profile("required = [\"lint\", \"windows\"]\n[[os_families]]\nname = \"linux\"\nworkflows = []\n[[os_families]]\nname = \"windows\"\nworkflows = [\"windows\"]\n");
    let Err(Stop::Red { line }) = p.check_families() else {
        panic!("red")
    };
    assert!(line.contains("first OS family linux"), "{line}");
}

/// M1c: a workflow in two families is red (one run would count for both).
#[test]
fn a_workflow_in_two_families_is_red() {
    let p = profile("required = [\"check\"]\n[[os_families]]\nname = \"linux\"\nworkflows = [\"check\"]\n[[os_families]]\nname = \"windows\"\nworkflows = [\"Check\"]\n");
    let Err(Stop::Red { line }) = p.check_families() else {
        panic!("red")
    };
    assert!(line.contains("two OS families"), "{line}");
}

/// A sound profile passes; so does one with no families.
#[test]
fn a_sound_profile_passes() {
    let p = profile("required = [\"check\", \"windows\"]\n[[os_families]]\nname = \"linux\"\nworkflows = [\"check\"]\n[[os_families]]\nname = \"windows\"\nworkflows = [\"windows\"]\n");
    assert!(p.check_families().is_ok());
    assert!(profile("required = [\"check\"]\n").check_families().is_ok());
}

/// M2: at the tag, a family whose workflow is not in `required` and has no run is still refused (the backstop beside `required`).
#[test]
fn the_tag_refuses_a_family_with_no_run_even_when_it_is_not_required() {
    let fam = families();
    let required = vec!["lint".to_string(), "check".to_string()];
    let runs = vec![
        run(1, "lint", "completed", "success", HEAD),
        run(2, "check", "completed", "success", HEAD),
    ];
    let none = set();
    let input = Input {
        slug: "FreeSynergy-Net/x",
        head: HEAD,
        runs: &runs,
        tree_equal: &none,
        required: &required,
        not_applicable: &[],
        defaulted: false,
        only_branch: None,
        families: &fam,
        gate: Gate::Tag,
        tags: &BTreeSet::new(),
        own_tag: "",
    };
    let Err(Stop::Halt { reason, needs }) = judge(&input) else {
        panic!("refused")
    };
    assert_eq!(reason, "ci-missing");
    assert!(needs.contains("windows"), "{needs}");
}
