//! Runs of writing workflows: the dry-run gate, the write lock, the log cap, the process group and the program folder.
#![cfg(unix)]

mod support;

use serde_json::json;
use support::{call, fake_script, run_id, setup, wait_done};

#[test]
fn a_real_run_of_a_writing_workflow_needs_a_finished_dry_run_of_the_same_params_once() {
    let (_dir, s) = setup("runs-gate");
    let params = json!({ "repo": "fs-x", "n": 1 });
    let real = |after: Option<&str>, p: &serde_json::Value| {
        let mut args = json!({ "name": "push", "params": p, "dry_run": false });
        if let Some(a) = after {
            args["after_dry_run"] = json!(a);
        }
        call(&s, "workflow-run", &args)
    };
    assert_eq!(real(None, &params).1["code"], "dry-run-needed");
    let dry = run_id(
        &call(
            &s,
            "workflow-run",
            &json!({ "name": "push", "params": params }),
        )
        .1,
    );
    wait_done(&s, &dry);
    let (_, log) = call(&s, "workflow-run-log", &json!({ "run_id": dry }));
    assert_eq!(log["text"], "push --dry-run fs-x 1\n");
    assert_eq!(
        real(Some(&dry), &json!({ "repo": "fs-y", "n": 1 })).1["code"],
        "dry-run-mismatch"
    );
    assert_eq!(
        real(Some(&"0".repeat(32)), &params).1["code"],
        "run-unknown"
    );
    let (error, started) = real(Some(&dry), &params);
    assert!(!error, "{started}");
    let id = run_id(&started);
    assert_eq!(wait_done(&s, &id)["exit_code"], 0);
    assert_eq!(
        call(&s, "workflow-run-log", &json!({ "run_id": id })).1["text"],
        "push fs-x 1\n"
    );
    assert_eq!(real(Some(&dry), &params).1["code"], "dry-run-used");
}

#[test]
fn a_dry_run_that_failed_or_is_unfinished_does_not_open_the_gate() {
    let (dir, s) = setup("runs-gate-fail");
    fake_script(&dir, "push-script", "sleep 1; exit 1");
    let params = json!({ "repo": "fs-x", "n": 1 });
    let dry = run_id(
        &call(
            &s,
            "workflow-run",
            &json!({ "name": "push", "params": params }),
        )
        .1,
    );
    let args = json!({ "name": "push", "params": params, "dry_run": false, "after_dry_run": dry });
    assert_eq!(call(&s, "workflow-run", &args).1["code"], "dry-run-failed");
    wait_done(&s, &dry);
    assert_eq!(call(&s, "workflow-run", &args).1["code"], "dry-run-failed");
}

#[test]
fn only_one_writing_run_goes_at_a_time_and_the_lock_is_given_back() {
    let (_dir, s) = setup("runs-lock");
    let first = run_id(
        &call(
            &s,
            "workflow-run",
            &json!({ "name": "slow-push", "dry_run": false }),
        )
        .1,
    );
    assert_eq!(
        call(
            &s,
            "workflow-run",
            &json!({ "name": "slow-push", "dry_run": false })
        )
        .1["code"],
        "write-busy"
    );
    wait_done(&s, &first);
    std::thread::sleep(std::time::Duration::from_millis(300));
    let (error, again) = call(
        &s,
        "workflow-run",
        &json!({ "name": "slow-push", "dry_run": false }),
    );
    assert!(!error, "{again}");
    wait_done(&s, &run_id(&again));
}

#[test]
fn a_command_that_floods_the_log_is_stopped_and_says_so() {
    let (_dir, s) = setup("runs-flood");
    let id = run_id(&call(&s, "workflow-run", &json!({ "name": "flood" })).1);
    let done = wait_done(&s, &id);
    assert_eq!(
        (done["log_capped"].clone(), done["exit_code"].clone()),
        (json!(true), serde_json::Value::Null)
    );
}

#[test]
fn a_grandchild_that_goes_on_writing_is_killed_with_the_command_at_the_cap() {
    let (dir, s) = setup("runs-group");
    // The command starts a writer in the background and waits; the writer must die with the group.
    fake_script(&dir, "flood-script", "(while true; do echo xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx; done) &\nsleep 30");
    let id = run_id(&call(&s, "workflow-run", &json!({ "name": "flood" })).1);
    let done = wait_done(&s, &id);
    assert_eq!(done["log_capped"], true);
    let log = dir.join("runs").join(&id).join("log");
    std::thread::sleep(std::time::Duration::from_millis(500));
    let size = std::fs::metadata(&log).unwrap().len();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(
        std::fs::metadata(&log).unwrap().len(),
        size,
        "the grandchild must be dead: the log no longer grows"
    );
}

#[test]
fn a_writing_workflow_runs_only_a_program_from_the_bin_dir() {
    let (dir, mut s) = setup("runs-bin");
    s.bin_dir = Some(dir.join("empty"));
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    assert_eq!(
        call(
            &s,
            "workflow-run",
            &json!({ "name": "slow-push", "dry_run": false })
        )
        .1["code"],
        "program-missing"
    );
    // The refusal gave the lock back.
    s.bin_dir = Some(dir.clone());
    assert!(
        !call(
            &s,
            "workflow-run",
            &json!({ "name": "slow-push", "dry_run": false })
        )
        .0
    );
}
