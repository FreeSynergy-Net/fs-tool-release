//! Runs: start, status, log, parameter checks and the environment of the command.
#![cfg(unix)]

mod support;

use serde_json::json;
use support::{call, fake_script, run_id, setup, wait_done};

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
    for fine in ["fs-module-event", "v1.2_x"] {
        let (error, answer) = call(
            &s,
            "workflow-run",
            &json!({ "name": "echo", "params": { "word": fine } }),
        );
        assert!(!error, "{fine}: {answer}");
    }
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
