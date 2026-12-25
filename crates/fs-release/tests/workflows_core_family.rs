//! The job `core-family` of `check.yml`: the same shape as the job `wasm` (checkout, detect that only reads the data of the workflow revision, the install and the gate only on a match, a last step that refuses a job that was not decided); no input of the caller reaches the command.

use std::fs;
use std::path::Path;

use serde_norway::Value;

const MATCH: &str = "steps.detect.outputs.core-family == 'true'";

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn the_order_is_checkout_detect_toolchain_install_gate_and_the_refusal_of_a_skip() {
    let w = workflow();
    let job = &w["jobs"]["core-family"];
    let steps = job["steps"].as_sequence().unwrap();
    assert_eq!(
        steps.len(),
        6,
        "checkout, detect, toolchain, install, gate, refusal; nothing else"
    );
    assert!(steps[0]["uses"]
        .as_str()
        .unwrap()
        .starts_with("actions/checkout@"));
    assert_eq!(
        steps[0]["with"]["persist-credentials"].as_bool(),
        Some(false)
    );
    assert_eq!(steps[1]["id"].as_str(), Some("detect"));
    let call = steps[4]["run"].as_str().unwrap();
    assert_eq!(
        call,
        "\"$RUNNER_TEMP/fscf/bin/fs-ci\" check-core-family --repo \"${REPO##*/}\" --dir ."
    );
    for flag in ["--data", "--cargo", "--base", "--gh"] {
        assert!(!call.contains(flag), "{flag}");
    }
    for (i, s) in steps.iter().enumerate() {
        match i {
            2..=4 => assert_eq!(s["if"].as_str(), Some(MATCH), "step {i}"),
            _ => assert!(s.get("if").is_none(), "step {i} has an if"),
        }
        assert!(s.get("continue-on-error").is_none(), "step {i}");
    }
    assert!(
        job.get("needs").is_none()
            && job.get("if").is_none()
            && job.get("continue-on-error").is_none()
    );
    let last = steps[5]["run"].as_str().unwrap();
    assert!(last.contains("true|false") && last.contains("exit 2"));
    assert_eq!(
        steps[5]["env"]["DECIDED"].as_str(),
        Some("${{ steps.detect.outputs.core-family }}")
    );
}

#[test]
fn detect_reads_the_data_of_the_workflow_revision_and_never_writes_the_environment() {
    let w = workflow();
    let detect = w["jobs"]["core-family"]["steps"][1]["run"]
        .as_str()
        .unwrap();
    assert!(detect.contains(".workflow_sha"));
    assert!(detect.contains(
        "raw.githubusercontent.com/FreeSynergy-Net/fs-tool-release/$REV/data/core-family.toml"
    ));
    assert!(detect.contains("curl -fsS") && detect.contains("^[A-Za-z0-9._-]+$"));
    let all = serde_norway::to_string(&w["jobs"]["core-family"]).unwrap();
    assert!(
        !all.contains("GITHUB_ENV") && !all.contains("GITHUB_PATH"),
        "{all}"
    );
}
