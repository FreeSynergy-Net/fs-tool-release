//! The job `frozen-dependency` of `check.yml`: checkout, detect (reads only), revision, toolchain, install at the revision on every run (never cached),
//! the gate (`--repo` only for the owner FreeSynergy-Net, never from an input) and the refusal of a skipped decision.

use std::fs;
use std::path::Path;

use serde_norway::Value;

const MATCH: &str = "steps.detect.outputs.frozen-dependency == 'true'";

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn the_order_is_checkout_detect_revision_toolchain_install_gate_and_the_refusal() {
    let w = workflow();
    let job = &w["jobs"]["frozen-dependency"];
    let steps = job["steps"].as_sequence().unwrap();
    assert_eq!(
        steps.len(),
        7,
        "checkout, detect, revision, toolchain, install, gate, refusal; nothing else"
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
    assert_eq!(steps[2]["id"].as_str(), Some("rev"));
    for (i, s) in steps.iter().enumerate() {
        match i {
            2..=5 => assert_eq!(s["if"].as_str(), Some(MATCH), "step {i}"),
            _ => assert!(s.get("if").is_none(), "step {i} has an if"),
        }
        assert!(s.get("continue-on-error").is_none(), "step {i}");
    }
    assert!(
        job.get("needs").is_none()
            && job.get("if").is_none()
            && job.get("continue-on-error").is_none()
    );
    let last = steps[6]["run"].as_str().unwrap();
    assert!(last.contains("true|false") && last.contains("exit 2"));
    assert_eq!(
        steps[6]["env"]["DECIDED"].as_str(),
        Some("${{ steps.detect.outputs.frozen-dependency }}")
    );
}

#[test]
fn no_step_caches_the_binary_the_caller_repo_could_plant_one() {
    let w = workflow();
    let steps = w["jobs"]["frozen-dependency"]["steps"]
        .as_sequence()
        .unwrap();
    for (i, s) in steps.iter().enumerate() {
        let uses = s["uses"].as_str().unwrap_or("");
        assert!(!uses.starts_with("actions/cache"), "step {i} caches");
        assert!(!uses.contains("cache@"), "step {i} caches");
    }
    let rev = steps[2]["run"].as_str().unwrap();
    assert!(rev.contains(".workflow_sha") && rev.contains("^[0-9a-f]{40}$"));
}

#[test]
fn the_install_names_the_revision_and_the_lock_and_the_gate_binds_repo_to_the_owner() {
    let w = workflow();
    let steps = w["jobs"]["frozen-dependency"]["steps"]
        .as_sequence()
        .unwrap();
    // the install is the action tool-bin at the revision of the step `rev` (an attested prebuilt binary, never a cache; a source build with --locked only when the revision has none)
    let install = &steps[4];
    assert!(install["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"));
    assert_eq!(
        install["with"]["rev"].as_str(),
        Some("${{ steps.rev.outputs.rev }}")
    );
    assert_eq!(install["with"]["crate"].as_str(), Some("fs-release-chain"));
    let gate = steps[5]["run"].as_str().unwrap();
    assert!(gate.contains("${REPO%%/*}\" = FreeSynergy-Net") && gate.contains("--repo \"$NAME\""));
    assert!(gate.contains("^[A-Za-z0-9._-]+$"));
    assert_eq!(gate.matches("check-frozen-dependency --dir .").count(), 2);
    let all = serde_norway::to_string(&w["jobs"]["frozen-dependency"]["steps"]).unwrap();
    assert!(
        !all.contains("GITHUB_ENV") && !all.contains("GITHUB_PATH") && !all.contains("inputs."),
        "{all}"
    );
}
