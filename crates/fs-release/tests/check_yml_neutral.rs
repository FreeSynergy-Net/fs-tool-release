//! The neutral step of `check.yml`: input, place, result line and the shell block itself (run with a stub `cargo` and a stub `fs-neutral-check`).

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_norway::Value;

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> Vec<Value> {
    w["jobs"]["check"]["steps"].as_sequence().unwrap().clone()
}

fn id_of(s: &Value) -> Option<&str> {
    s["id"].as_str()
}

fn block() -> String {
    let w = workflow();
    let s = steps(&w);
    let step = s
        .iter()
        .find(|s| id_of(s) == Some("neutral-check"))
        .unwrap();
    step["run"].as_str().unwrap().to_string()
}

#[test]
fn input_default_place_and_result_line() {
    let w = workflow();
    let input = &w["on"]["workflow_call"]["inputs"]["neutral"];
    assert_eq!(input["default"].as_str(), Some("warn"));
    let s = steps(&w);
    let ids: Vec<&str> = s.iter().filter_map(id_of).collect();
    let at = |n: &str| ids.iter().position(|i| *i == n).unwrap();
    assert!(
        at("gates-fmt-clippy") < at("neutral-check"),
        "after the gates"
    );
    let step = &s[s
        .iter()
        .position(|s| id_of(s) == Some("neutral-check"))
        .unwrap()];
    assert_eq!(step["continue-on-error"].as_bool(), Some(true));
    assert_eq!(step["if"].as_str(), Some("inputs.neutral != 'off'"));
    let all = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml"),
    )
    .unwrap();
    assert!(
        all.contains("neutral-check ${{ steps.neutral-check.outcome }}"),
        "result line"
    );
    assert!(block().lines().count() <= 10, "at most 10 lines of shell");
}

/// Runs the block; `job` is the JSON of the `job` context. Returns (rc, log of the stubs).
fn run(mode: &str, rev: &str, job: &str) -> (i32, String) {
    let d = tempfile::tempdir().unwrap();
    let bin = d.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = d.path().join("log");
    let stub = |p: &Path, name: &str| {
        fs::write(
            p,
            format!("#!/bin/sh\necho \"{name} $*\" >> {}\n", log.display()),
        )
        .unwrap();
        Command::new("chmod").arg("+x").arg(p).status().unwrap();
    };
    stub(&bin.join("cargo"), "cargo");
    let tmp = d.path().join("tmp");
    fs::create_dir_all(tmp.join("fsnc/bin")).unwrap();
    stub(&tmp.join("fsnc/bin/fs-neutral-check"), "fs-neutral-check");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let rc = Command::new("bash")
        .args(["-c", &block()])
        .env("PATH", path)
        .env("MODE", mode)
        .env("INPUT_REV", rev)
        .env("JOB", job)
        .env("RUNNER_TEMP", &tmp)
        .env("CARGO_HOME", d.path().join("cargo-home"))
        .status()
        .unwrap()
        .code()
        .unwrap();
    (rc, fs::read_to_string(&log).unwrap_or_default())
}

fn job(repo: &str, sha: &str) -> String {
    format!("{{\"workflow_repository\": \"{repo}\", \"workflow_sha\": \"{sha}\"}}")
}

/// Regression (fs-workflows / fs-surveys, `failed to select a version for fs-kernel-registry ^0.7.4`, candidates up to 0.6.19):
/// the stale cargo index of a restored cache is dropped BEFORE the install; the test never touches the real `CARGO_HOME`.
#[test]
fn stale_registry_index_is_dropped_before_install() {
    let b = block();
    let rm = b
        .find("rm -rf \"${CARGO_HOME:-$HOME/.cargo}\"/registry/index")
        .expect("index refresh");
    assert!(
        rm < b.find("cargo install").unwrap(),
        "refresh before install"
    );
}

#[test]
fn modes_and_revisions() {
    let (rc, log) = run("warn", SHA, "{}");
    assert_eq!(rc, 0);
    assert!(
        log.contains(&format!("--rev {SHA} --locked"))
            && log.contains("fs-neutral-check . --mode warn"),
        "{log}"
    );
    let (rc, log) = run("block", "", &job("FreeSynergy-Net/fs-tool-release", SHA));
    assert!(
        rc == 0 && log.contains(SHA) && log.contains("--mode block"),
        "{log}"
    );
    let (rc, log) = run("block", "", &job("FreeSynergy/fs-release", SHA));
    assert!(rc == 0 && log.contains(SHA), "{log}");
}

#[test]
fn bad_input_is_exit_2_before_anything_is_installed() {
    for (mode, rev, j) in [
        ("loud", SHA, "{}".to_string()),
        ("warn", "main", "{}".to_string()),
        ("warn", "abc123", "{}".to_string()),
        ("warn", "", job("someone/else", SHA)),
        ("warn", "", job("evil/fs-release", SHA)),
        ("warn", "", "{}".to_string()),
        ("warn", "", job("FreeSynergy-Net/fs-tool-release", "abc")),
    ] {
        let (rc, log) = run(mode, rev, &j);
        assert_eq!(rc, 2, "{mode} {rev} {j}");
        assert!(log.is_empty(), "nothing installed or run: {log}");
    }
}
