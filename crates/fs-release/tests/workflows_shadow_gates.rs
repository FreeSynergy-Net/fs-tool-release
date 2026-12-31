//! The workflow `shadow-gates.yml`: the shadow run of the gates on one org repo builds the code of any org repo, so it keeps no cache, starts only by hand on main, reads only,
//! and passes its two inputs through env (never into the shell text).
//! Pattern: Specification (one test per promise of the workflow header).

use std::fs;
use std::path::Path;

use serde_norway::Value;

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/shadow-gates.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> &Vec<Value> {
    w["jobs"]["shadow"]["steps"].as_sequence().unwrap()
}

#[test]
fn the_toolchain_step_keeps_no_cache_and_no_step_restores_one() {
    let w = workflow();
    let toolchain: Vec<&Value> = steps(&w)
        .iter()
        .filter(|s| {
            s["uses"].as_str().is_some_and(|u| {
                u.starts_with("FreeSynergy-Net/fs-tool-release/actions/setup-rust@")
            })
        })
        .collect();
    assert_eq!(toolchain.len(), 1, "one toolchain step");
    assert_eq!(toolchain[0]["with"]["cache"].as_str(), Some("false"));
    for s in steps(&w) {
        let uses = s["uses"].as_str().unwrap_or("");
        assert!(
            !uses.contains("rust-cache") && !uses.starts_with("actions/cache"),
            "no cache step: {uses}"
        );
    }
}

#[test]
fn it_starts_only_by_hand_on_main_and_reads_only() {
    let w = workflow();
    let triggers = w["on"].as_mapping().unwrap();
    assert_eq!(triggers.len(), 1, "workflow_dispatch and nothing else");
    assert!(triggers.contains_key("workflow_dispatch"));
    assert_eq!(
        w["jobs"]["shadow"]["if"].as_str(),
        Some("github.ref == 'refs/heads/main'")
    );
    let perms = w["permissions"].as_mapping().unwrap();
    assert_eq!(perms.len(), 1);
    assert_eq!(perms["contents"].as_str(), Some("read"));
}

#[test]
fn the_inputs_reach_the_shell_only_through_env() {
    let w = workflow();
    for s in steps(&w) {
        if let Some(run) = s["run"].as_str() {
            assert!(
                !run.contains("${{"),
                "no expression inside a run text: {run}"
            );
        }
    }
}

#[test]
fn the_mode_input_is_a_choice_of_three_and_no_checkout_keeps_credentials() {
    let w = workflow();
    let input = &w["on"]["workflow_dispatch"]["inputs"]["mode"];
    assert_eq!(input["type"].as_str(), Some("choice"));
    let options: Vec<&str> = input["options"]
        .as_sequence()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(options, ["no-test", "like-ci", "audit"]);
    for s in steps(&w) {
        if s["uses"]
            .as_str()
            .is_some_and(|u| u.starts_with("actions/checkout@"))
        {
            assert_eq!(s["with"]["persist-credentials"].as_bool(), Some(false));
        }
    }
}

/// Run the input check of the workflow with `repo` and `mode`; whether it passed.
fn check_passes(repo: &str, mode: &str) -> bool {
    let w = workflow();
    let step = steps(&w)
        .iter()
        .find(|s| {
            s["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("Check the inputs"))
        })
        .expect("the input check step");
    std::process::Command::new("bash")
        .arg("-c")
        .arg(step["run"].as_str().unwrap())
        .env("REPO", repo)
        .env("MODE", mode)
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn only_an_fs_repo_of_the_org_passes_the_input_check() {
    assert!(check_passes(
        "FreeSynergy-Net/fs-module-messages",
        "no-test"
    ));
    assert!(check_passes("FreeSynergy-Net/fs-core-engine", "audit"));
    for repo in [
        "FreeSynergy-Net/Blinc",
        "FreeSynergy-Net/blinc-mirror",
        "FreeSynergy-Net/fs-x/../y",
        "FreeSynergy-Net/fs-",
        "Other/fs-module-messages",
        "fs-module-messages",
    ] {
        assert!(!check_passes(repo, "no-test"), "{repo}");
    }
    assert!(!check_passes("FreeSynergy-Net/fs-module-messages", "full"));
}

#[test]
fn the_binary_and_the_old_gate_are_hashed_before_and_after_the_run() {
    let w = workflow();
    let run = steps(&w)
        .iter()
        .find(|s| {
            s["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("Shadow run"))
        })
        .and_then(|s| s["run"].as_str())
        .expect("the shadow run step");
    assert!(run.contains("sha256sum target/debug/fs-ci scripts/gates.sh"));
    assert!(run.contains("before: ") && run.contains("after:  "));
    assert!(run.contains("changed during the run"));
}

#[test]
fn the_shadow_run_step_ends_with_the_return_code_of_the_shadow_run() {
    let w = workflow();
    let run = steps(&w)
        .iter()
        .find(|s| {
            s["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("Shadow run"))
        })
        .and_then(|s| s["run"].as_str())
        .expect("the shadow run step");
    let last = run
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap();
    assert!(
        last.trim_start().starts_with("exit \"$rc\""),
        "the last line is {last}"
    );
}
