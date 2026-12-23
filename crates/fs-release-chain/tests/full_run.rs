//! CI relief CR-2: a landing needs the FULL run (`workflow_dispatch`) of the workflows the profile names; a cheap push run never counts,
//! `full-run` starts it, `merge-ff` itself refuses without it.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::meta::Reach;
use fs_tool_sys::outcome::Outcome;
use landing::{ready, target, OURS};
use support::flow::stopped_at;
use support::runs::run_json_events;
use support::{git, World};

type Row = (
    u64,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// A world whose profile asks the full run of `check`; GitHub shows the given runs at the new head.
fn asked(rows: &[Row]) -> (World, String) {
    let (w, _) = ready();
    let profile = w.work().join(".fs/release.toml");
    let text = fs::read_to_string(&profile).unwrap();
    fs::write(&profile, format!("{text}full_on_land = [\"check\"]\n")).unwrap();
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "full run asked"]);
    let sha = w.head();
    w.approve(&sha, "JA");
    w.runs(OURS, &run_json_events(&sha, rows));
    (w, sha)
}

fn step(w: &World, sha: &str, name: &str) -> Outcome {
    w.run_target(target(w, sha, true), Reach::Public, &[name.to_string()])
}

const PUSH_ONLY: [Row; 2] = [
    (
        1,
        "check",
        "unreviewed/feat",
        "push",
        "completed",
        "success",
    ),
    (4, "lint", "unreviewed/feat", "push", "completed", "success"),
];

#[test]
fn a_push_run_is_not_the_full_run_it_is_started_and_waited_for() {
    let (w, sha) = asked(&PUSH_ONLY);
    git(&w.work(), &["push", "--quiet", "origin", "unreviewed/feat"]);
    let o = step(&w, &sha, "full-run");
    assert_eq!(stopped_at(&o), "halt full-run ci-pending", "{}", o.line());
    assert_eq!(
        w.count("workflow run check.yml"),
        1,
        "started once, on the branch"
    );
    assert!(w.calls().contains("--ref unreviewed/feat"), "{}", w.calls());
}

#[test]
fn a_green_full_run_at_the_head_passes_and_starts_nothing() {
    let mut rows = PUSH_ONLY.to_vec();
    rows.push((
        9,
        "check",
        "feat",
        "workflow_dispatch",
        "completed",
        "success",
    ));
    let (w, sha) = asked(&rows);
    let o = step(&w, &sha, "full-run");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_eq!(w.count("workflow run"), 0);
}

#[test]
fn a_red_or_running_full_run_is_red_or_a_halt() {
    let mut rows = PUSH_ONLY.to_vec();
    rows.push((
        9,
        "check",
        "feat",
        "workflow_dispatch",
        "completed",
        "failure",
    ));
    let (w, sha) = asked(&rows);
    assert_eq!(stopped_at(&step(&w, &sha, "full-run")), "red full-run");
    let mut rows = PUSH_ONLY.to_vec();
    rows.push((
        9,
        "check",
        "unreviewed/feat",
        "workflow_dispatch",
        "in_progress",
        "",
    ));
    let (w, sha) = asked(&rows);
    assert_eq!(
        stopped_at(&step(&w, &sha, "full-run")),
        "halt full-run ci-pending"
    );
    assert_eq!(
        w.count("workflow run"),
        0,
        "a running full run is waited for, not started again"
    );
}

#[test]
fn merge_ff_itself_refuses_a_head_without_its_full_run() {
    let (w, sha) = asked(&PUSH_ONLY);
    let o = step(&w, &sha, "merge-ff");
    assert_eq!(
        stopped_at(&o),
        "halt merge-ff full-run-missing",
        "{}",
        o.line()
    );
    assert_ne!(git(&w.origin(), &["rev-parse", "main"]), sha);
    assert_eq!(w.count("workflow run"), 0, "merge-ff never starts a run");
    let mut rows = PUSH_ONLY.to_vec();
    rows.push((
        9,
        "check",
        "feat",
        "workflow_dispatch",
        "completed",
        "success",
    ));
    let (w, sha) = asked(&rows);
    let o = step(&w, &sha, "merge-ff");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert_eq!(git(&w.origin(), &["rev-parse", "main"]), sha);
}
