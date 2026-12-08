//! `platform-check --hold` and `--list-ratchet`: the shipped list, the ratchet, the red rule, the Linux job of the workflow.

use std::collections::BTreeSet;
use std::path::Path;

use fs_release::platform_check::hold::{ratchet, HoldList, EMBEDDED};
use fs_release::platform_check::{hold_exit_code, Verdict, LINUX_ONLY};

const NONE: [String; 0] = [];

fn list(crates: &str, left: &str) -> HoldList {
    HoldList::parse(&format!(
        "target = \"t\"\n[[repo]]\nrepo = \"o/r\"\nrepository_id = 7\ncrates = [{crates}]\n{left}"
    ))
    .unwrap()
}

fn left(reason: &str) -> String {
    format!("[[left]]\nrepo = \"o/r\"\ncrate = \"b\"\nreason = \"{reason}\"\n")
}

#[test]
fn a_crate_leaves_only_with_a_reason() {
    let base = list("\"a\", \"b\"", "");
    assert_eq!(ratchet(&base, &list("\"a\", \"b\", \"c\"", "")), NONE);
    assert_eq!(
        ratchet(&base, &list("\"a\"", &left("needs a C part"))),
        NONE
    );
    assert_eq!(ratchet(&base, &list("\"a\"", "")).len(), 1);
    assert_ne!(ratchet(&base, &list("\"a\"", &left(" "))), NONE);
    assert_eq!(
        ratchet(&base, &HoldList::parse("target = \"t\"").unwrap()).len(),
        2
    );
}

#[test]
fn a_reason_line_stays_until_the_crate_is_back_and_a_rename_is_no_way_out() {
    let base = list("\"a\"", &left("why"));
    assert_eq!(ratchet(&base, &list("\"a\"", "")).len(), 1);
    assert_eq!(ratchet(&base, &list("\"a\", \"b\"", "")), NONE);
    assert_ne!(ratchet(&base, &list("\"a\", \"b\"", &left("why"))), NONE);
    let mut renamed = list("\"a\"", &left("why"));
    renamed.repo[0].repo = "o/new".into();
    assert_eq!(ratchet(&base, &renamed), NONE);
    assert_eq!(renamed.crates_of(7, "o/other"), ["a"]);
    assert_eq!(base.crates_of(0, "o/r"), ["a"]);
}

#[test]
fn only_green_is_green() {
    let row = |v| vec![("a".to_string(), v)];
    assert_eq!(hold_exit_code(&row(Verdict::Green)), 0);
    assert_eq!(hold_exit_code(&row(Verdict::Error("e".into()))), 1);
    assert_eq!(hold_exit_code(&row(Verdict::NotRun("gone".into()))), 1);
    assert_eq!(hold_exit_code(&[]), 1);
}

#[test]
fn the_shipped_list_is_sound() {
    let l = HoldList::parse(EMBEDDED).unwrap();
    assert!(LINUX_ONLY.iter().any(|p| p.target() == l.target));
    assert_eq!(ratchet(&l, &l), NONE);
    let mut seen = BTreeSet::new();
    for e in &l.repo {
        assert!(e.repository_id != 0 && !e.crates.is_empty(), "{}", e.repo);
        for c in &e.crates {
            assert!(seen.insert((e.repo.clone(), c.clone())), "{} {c}", e.repo);
        }
    }
}

#[test]
fn the_hold_job_runs_on_linux_and_calls_the_gate() {
    let p =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/_platform-check.yml");
    let w: serde_norway::Value =
        serde_norway::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let job = &w["jobs"]["hold"];
    assert_eq!(job["runs-on"].as_str(), Some("ubuntu-24.04"));
    assert_eq!(job["if"].as_str(), Some("inputs.hold"));
    assert_eq!(w["jobs"]["platform"]["if"].as_str(), Some("!inputs.hold"));
    let runs: String = job["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .filter_map(|s| s["run"].as_str())
        .collect();
    assert!(runs.contains("platform-check . --hold --repo \"$REPO\" --repo-id \"$REPO_ID\""));
}
