//! The closed JSON of the run wire (`status --json`, `runs show --json`) on fake facts: one test per state word, the phase
//! mapping and the exact shape of the output.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/status.rs"]
mod helpers;
#[path = "support/rows.rs"]
mod rows;
#[path = "support/mod.rs"]
mod support;

use fs_release_chain::status::phase::Phase;
use fs_release_chain::status::state::StepState;
use fs_release_chain::status::steps;
use std::fs;

use helpers::{data, green, push_feat, status_of, yes};
use serde_json::Value;
use support::{git, run_json, World, SLUG};

fn json_of(w: &World) -> Value {
    serde_json::from_str(&status_of(w).json()).unwrap()
}

fn step<'a>(json: &'a Value, id: &str) -> &'a Value {
    json["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap()
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn the_state_word_done_is_printed_for_a_done_step() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    let json = json_of(&w);
    assert_eq!(step(&json, "8")["state"], "done");
}

#[test]
fn the_state_word_running_is_printed_for_a_run_in_progress() {
    let w = World::new();
    let head = push_feat(&w);
    w.runs(
        SLUG,
        &run_json(&head, &[(1, "check", "unreviewed/feat", "in_progress", "")]),
    );
    assert_eq!(step(&json_of(&w), "8")["state"], "running");
}

#[test]
fn the_state_word_waits_is_printed_with_its_reason() {
    let w = World::new();
    let json = json_of(&w);
    let six = step(&json, "6");
    assert_eq!(six["state"], "waits");
    assert_ne!(six["reason"].as_str().unwrap(), "");
}

#[test]
fn the_state_word_red_is_printed_for_a_failed_run() {
    let w = World::new();
    let head = push_feat(&w);
    w.runs(
        SLUG,
        &run_json(
            &head,
            &[(1, "check", "unreviewed/feat", "completed", "failure")],
        ),
    );
    assert_eq!(step(&json_of(&w), "8")["state"], "red");
}

#[test]
fn the_state_word_unread_is_printed_for_a_step_without_a_reader() {
    let w = World::new();
    assert_eq!(step(&json_of(&w), "7")["state"], "unread");
}

#[test]
fn every_state_has_one_closed_word() {
    let reason = fs_release_chain::status::state::Reason::default;
    let words: Vec<&str> = [
        StepState::Done(reason()),
        StepState::Running(reason()),
        StepState::Waits(reason()),
        StepState::Red(reason()),
        StepState::Unread(reason()),
    ]
    .iter()
    .map(StepState::word)
    .collect();
    assert_eq!(words, ["done", "running", "waits", "red", "unread"]);
}

#[test]
fn the_phase_of_each_step_is_read_from_the_data_file() {
    let specs = steps::parse(&data("build-status-steps.toml")).unwrap();
    let phases: Vec<(&str, Phase)> = specs.iter().map(|s| (s.id.as_str(), s.phase)).collect();
    let expected = [
        ("1", Phase::Decide),
        ("2", Phase::Decide),
        ("3", Phase::Decide),
        ("4", Phase::Decide),
        ("5", Phase::Decide),
        ("6", Phase::Decide),
        ("7", Phase::Build),
        ("8", Phase::Land),
        ("9", Phase::Land),
        ("10", Phase::Land),
        ("11", Phase::Release),
        ("12", Phase::Release),
        ("13", Phase::Done),
    ];
    assert_eq!(phases, expected);
    let json = json_of(&World::new());
    assert_eq!(step(&json, "7")["phase"], "build");
    assert_eq!(step(&json, "13")["phase"], "done");
}

#[test]
fn a_step_without_a_phase_or_with_another_word_is_refused() {
    let text = data("build-status-steps.toml");
    assert!(steps::parse(&text.replacen("phase = \"decide\"\n", "", 1)).is_err());
    assert!(steps::parse(&text.replacen("phase = \"decide\"", "phase = \"later\"", 1)).is_err());
}

#[test]
fn the_output_has_exactly_the_closed_shape() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    yes(&w, &head);
    let json = json_of(&w);
    assert_eq!(
        keys(&json),
        ["branch", "head", "repo", "run", "siblings", "steps"]
    );
    assert_eq!(json["branch"], "feat");
    assert_eq!(json["head"], head);
    assert!(
        json["run"].is_null(),
        "a branch without a run has no run id"
    );
    let steps = json["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 13);
    for s in steps {
        assert_eq!(
            keys(s),
            ["actor", "id", "phase", "reason", "state", "title"]
        );
    }
    assert_eq!(json["siblings"].as_array().unwrap().len(), 0);
}

#[test]
fn a_sibling_branch_is_listed_with_its_worded_reason() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    git(
        &w.work(),
        &[
            "checkout",
            "--quiet",
            "-b",
            "unreviewed/other",
            "origin/main",
        ],
    );
    fs::write(w.work().join("other"), "x\n").unwrap();
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "other"]);
    git(
        &w.work(),
        &["push", "--quiet", "origin", "unreviewed/other"],
    );
    git(&w.work(), &["checkout", "--quiet", "unreviewed/feat"]);
    let json = json_of(&w);
    let siblings = json["siblings"].as_array().unwrap();
    assert_eq!(siblings.len(), 1);
    assert_eq!(keys(&siblings[0]), ["branch", "reason"]);
    assert_eq!(siblings[0]["branch"], "unreviewed/other");
    assert!(siblings[0]["reason"]
        .as_str()
        .unwrap()
        .contains("unreviewed/other is open"));
}
