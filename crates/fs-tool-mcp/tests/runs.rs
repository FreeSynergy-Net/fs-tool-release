//! Runs: start, status, log, parameter checks, the dry-run gate, the write lock, the log cap.
#![cfg(unix)]

mod support;

use serde_json::json;
use support::{call, fake_script, server, wait_done, work_dir};

const ALLOW: &str = r#"
[[workflow]]
name = "echo"
description = "prints"
run = ["echo-script", "{word}"]
[[workflow.param]]
name = "word"
kind = "word"

[[workflow]]
name = "fail"
description = "exits 3"
run = ["fail-script"]

[[workflow]]
name = "flood"
description = "writes more than the cap"
run = ["flood-script"]

[[workflow]]
name = "push"
description = "writes"
writes = true
run = ["push-script", "{repo}", "{n}"]
dry_run = ["push-script", "--dry-run", "{repo}", "{n}"]
[[workflow.param]]
name = "repo"
kind = "word"
[[workflow.param]]
name = "n"
kind = "number"

[[workflow]]
name = "slow-push"
description = "writes slowly"
writes = true
require_dry_run = false
run = ["slow-script"]
"#;

fn setup(name: &str) -> (std::path::PathBuf, fs_tool_mcp::tools::Server) {
    let dir = work_dir(name);
    fake_script(&dir, "echo-script", "echo \"got $1\"");
    fake_script(&dir, "fail-script", "echo failing; exit 3");
    fake_script(
        &dir,
        "flood-script",
        "head -c 6000000 /dev/zero | tr '\\0' x; sleep 5",
    );
    fake_script(&dir, "push-script", "echo \"push $@\"");
    fake_script(&dir, "slow-script", "sleep 2; echo done");
    let s = server(&dir, ALLOW);
    (dir, s)
}

fn run_id(v: &serde_json::Value) -> String {
    v["run_id"].as_str().unwrap().to_owned()
}

#[test]
fn a_run_starts_in_the_background_and_its_status_and_log_are_read_later() {
    let (_dir, s) = setup("runs-echo");
    let (error, started) = call(
        &s,
        "workflow-run",
        &json!({ "name": "echo", "params": { "word": "hello" }, "caller": "session S" }),
    );
    assert!(!error);
    let id = run_id(&started);
    assert_eq!((id.len(), started["dry_run"].clone()), (32, json!(true)));
    let done = wait_done(&s, &id);
    assert_eq!(
        (done["exit_code"].clone(), done["caller"].clone()),
        (json!(0), json!("session S"))
    );
    let (_, log) = call(&s, "workflow-run-log", &json!({ "run_id": id }));
    assert_eq!(log["text"], "got hello\n");
    let (_, rest) = call(
        &s,
        "workflow-run-log",
        &json!({ "run_id": id, "offset": log["next_offset"].clone() }),
    );
    assert_eq!(rest["text"], "");
    let (_, part) = call(
        &s,
        "workflow-run-log",
        &json!({ "run_id": id, "offset": 4, "limit": 3 }),
    );
    assert_eq!(
        (part["text"].clone(), part["next_offset"].clone()),
        (json!("hel"), json!(7))
    );
}

#[test]
fn an_exit_code_is_reported_and_a_bad_run_id_is_refused() {
    let (_dir, s) = setup("runs-fail");
    let id = run_id(&call(&s, "workflow-run", &json!({ "name": "fail" })).1);
    assert_eq!(wait_done(&s, &id)["exit_code"], 3);
    for bad in ["../x", "ABCDEF", "", &"a".repeat(31)] {
        assert_eq!(
            call(&s, "workflow-run-status", &json!({ "run_id": bad })).1["code"],
            "run-id-bad",
            "{bad}"
        );
    }
    assert_eq!(
        call(
            &s,
            "workflow-run-status",
            &json!({ "run_id": "0".repeat(32) })
        )
        .1["code"],
        "run-unknown"
    );
}

#[test]
fn parameters_are_checked_by_kind_and_cannot_add_arguments() {
    let (_dir, s) = setup("runs-params");
    let code = |params: serde_json::Value| {
        call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": params }),
        )
        .1["code"]
            .clone()
    };
    assert_eq!(code(json!({})), "param-missing");
    assert_eq!(code(json!({ "word": "a", "extra": "b" })), "param-unknown");
    assert_eq!(code(json!({ "word": "--flag" })), "param-bad");
    for path in ["../../x", "/abs", "a/b", "..", ".", "a..b"] {
        assert_eq!(code(json!({ "word": path })), "param-bad", "{path}");
    }
    assert!(
        call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": { "word": "fs-module-event" } })
        )
        .0 == false
    );
    assert!(
        call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": { "word": "v1.2_x" } })
        )
        .0 == false
    );
    assert_eq!(code(json!({ "word": "a b" })), "param-bad");
    assert_eq!(code(json!({ "word": "a;rm" })), "param-bad");
    assert_eq!(code(json!({ "word": "$(x)" })), "param-bad");
    assert_eq!(code(json!({ "word": "" })), "param-bad");
    assert_eq!(code(json!({ "word": 5 })), "param-bad");
    assert_eq!(
        call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": "x" })
        )
        .1["code"],
        "param-bad"
    );
    assert_eq!(
        call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": { "word": "a" }, "dry_run": "yes" })
        )
        .1["code"],
        "param-bad"
    );
}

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
fn the_command_gets_only_the_listed_environment() {
    let (dir, s) = setup("runs-env");
    // `CARGO_PKG_NAME` is in the environment of every test run: the supervisor inherits it, the command must not.
    fake_script(
        &dir,
        "echo-script",
        "echo \"secret=${CARGO_PKG_NAME:-none}\"",
    );
    let id = run_id(
        &call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": { "word": "x" } }),
        )
        .1,
    );
    wait_done(&s, &id);
    assert_eq!(
        call(&s, "workflow-run-log", &json!({ "run_id": id })).1["text"],
        "secret=none\n"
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
