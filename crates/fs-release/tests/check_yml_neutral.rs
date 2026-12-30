//! The neutral step of `check.yml`: input, place, result line and the shell block itself (run with a stub `cargo` and a stub `fs-neutral-check`).

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_norway::Value;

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

/// The install is the action tool-bin in the step before the check: the revision is the input `blueprint-rev`, or when it is empty the
/// commit of this workflow file; the binary is the attested prebuilt one, a source build only when the revision has none.
#[test]
fn the_install_is_the_action_tool_bin_with_the_revision_of_the_input_or_the_workflow() {
    let s = steps(&workflow());
    let at = s
        .iter()
        .position(|s| id_of(s) == Some("neutral-check"))
        .unwrap();
    let install = &s[at - 1];
    assert!(install["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"));
    assert_eq!(install["if"].as_str(), Some("inputs.neutral != 'off'"));
    assert_eq!(install["continue-on-error"].as_bool(), Some(true));
    assert_eq!(
        install["with"]["rev"].as_str(),
        Some("${{ inputs.blueprint-rev }}")
    );
    assert_eq!(
        install["with"]["job-json"].as_str(),
        Some("${{ toJSON(job) }}")
    );
    assert_eq!(install["with"]["crate"].as_str(), Some("fs-neutral-check"));
    assert_eq!(
        install["with"]["root"].as_str(),
        Some("${{ runner.temp }}/fsnc")
    );
}

/// Runs the block (the mode check and the call of the installed binary, here a stub). Returns (rc, log of the stubs).
fn run(mode: &str) -> (i32, String) {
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
    let tmp = d.path().join("tmp");
    fs::create_dir_all(tmp.join("fsnc/bin")).unwrap();
    stub(&tmp.join("fsnc/bin/fs-neutral-check"), "fs-neutral-check");
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let rc = Command::new("bash")
        .args(["-c", &block()])
        .env("PATH", path)
        .env("MODE", mode)
        .env("RUNNER_TEMP", &tmp)
        .env("CARGO_HOME", d.path().join("cargo-home"))
        .status()
        .unwrap()
        .code()
        .unwrap();
    (rc, fs::read_to_string(&log).unwrap_or_default())
}

/// The stale cargo index of a restored cache is dropped BEFORE the source build (regression: `failed to select a version for fs-kernel-registry ^0.7.4`,
/// candidates up to 0.6.19); the source build is the fallback of the action tool-bin.
#[test]
fn stale_registry_index_is_dropped_before_the_source_build() {
    let b = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../actions/tool-bin/tool-bin.sh"),
    )
    .unwrap();
    let rm = b
        .find("rm -rf \"${CARGO_HOME:-$HOME/.cargo}\"/registry/index")
        .expect("index refresh");
    assert!(
        rm < b.find("cargo install").unwrap(),
        "refresh before install"
    );
}

#[test]
fn modes() {
    let (rc, log) = run("warn");
    assert_eq!(rc, 0);
    assert!(log.contains("fs-neutral-check . --mode warn"), "{log}");
    let (rc, log) = run("block");
    assert!(rc == 0 && log.contains("--mode block"), "{log}");
}

#[test]
fn a_bad_mode_is_exit_2_before_anything_runs() {
    for mode in ["loud", "", "WARN", "off"] {
        let (rc, log) = run(mode);
        assert_eq!(rc, 2, "{mode}");
        assert!(log.is_empty(), "nothing run: {log}");
    }
}
