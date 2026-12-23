//! Test of the named kind of verdict: one kind is asked, an unknown one is red, nothing falls back, the kind is shown.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;
use std::process::Command;

use fs_release_chain::approval::{verifiers, DEFAULT_KIND, ROWS_KIND, SESSION_KIND};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::{runner, Ctx, Timing};
use fs_tool_sys::outcome::Outcome;
use support::flow::stopped_at;
use support::World;

fn run_kind(w: &World, kind: &str, step: &str) -> Outcome {
    let r = w.runner();
    let mut ctx = Ctx::new(w.target(), Reach::Local, Timing::standard(), &r, &w.clock);
    ctx.verdict_kind = kind.to_string();
    let ledger = Ledger::new(&ctx.target.state_dir, &ctx.target.version);
    runner::execute(&ctx, &ledger, &[step.to_string()])
}

fn checker_asked(w: &World) -> bool {
    w.fake().join("approval-calls.log").exists()
}

#[test]
fn the_registry_holds_the_kinds_with_their_floors() {
    let kinds = verifiers();
    assert_eq!(
        kinds.keys().collect::<Vec<_>>(),
        [ROWS_KIND, DEFAULT_KIND, SESSION_KIND]
    );
    assert_eq!(kinds.get(ROWS_KIND).unwrap().reach_floor(), Reach::Public);
    assert_eq!(kinds.get("runner").unwrap().reach_floor(), Reach::Public);
    assert_eq!(
        kinds.get("session-unproven").unwrap().reach_floor(),
        Reach::Shared
    );
}

#[test]
fn an_unknown_kind_is_red_before_anything_runs_although_a_runner_proof_exists() {
    let w = World::new();
    w.approve(&w.head(), "JA");
    for kind in ["session", "Runner", ""] {
        for step in ["approval", "gates"] {
            let o = run_kind(&w, kind, step);
            assert_eq!(stopped_at(&o), "red preflight", "{kind:?}: {}", o.line());
            assert!(o.line().contains("unknown verdict kind"), "{}", o.line());
        }
    }
    assert!(!checker_asked(&w));
    assert_eq!(w.count("gates-ran"), 0);
}

#[test]
fn a_failed_runner_proof_does_not_fall_back_to_a_session_line() {
    let w = World::new();
    let sha = w.head();
    fs::write(
        w.root().join("verdict.md"),
        format!("JA am {sha}\nsession-verdict reviewer=a author=b model=c\n"),
    )
    .unwrap();
    let o = run_kind(&w, DEFAULT_KIND, "approval");
    assert_eq!(stopped_at(&o), "red approval", "{}", o.line());
    assert!(o.line().contains("no runner proof"), "{}", o.line());
}

#[test]
fn the_report_names_the_kind_in_its_first_line() {
    let w = World::new();
    let o = run_kind(&w, DEFAULT_KIND, "report");
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    let report = fs::read_to_string(w.root().join("state/report-0.0.9.txt")).unwrap();
    let first = report.lines().next().unwrap();
    assert!(first.ends_with(" verdict-kind=runner"), "{first}");
}

#[test]
fn the_kind_ends_the_first_line_of_the_output_even_when_the_line_is_cut() {
    let long = Outcome::Red {
        step: "x".into(),
        line: "y".repeat(500),
    };
    let line = long.line_with("verdict-kind=runner");
    assert_eq!(line.chars().count(), 220);
    assert!(line.ends_with(" verdict-kind=runner"), "{line}");
}

#[test]
fn the_program_prints_the_named_kind_in_its_first_line() {
    let w = World::new();
    for (extra, shown) in [
        (&[][..], "verdict-kind=runner"),
        (&["--verdict-kind", "other"][..], "verdict-kind=other"),
    ] {
        let o = Command::new(env!("CARGO_BIN_EXE_fs-release-chain"))
            .args(["step", "report", "--repo-dir"])
            .arg(w.root().join("no-such-dir"))
            .args(extra)
            .output()
            .unwrap();
        let out = String::from_utf8_lossy(&o.stdout);
        let first = out.lines().next().unwrap();
        assert!(first.ends_with(shown), "{first}");
        assert_eq!(o.status.code(), Some(1));
    }
}
