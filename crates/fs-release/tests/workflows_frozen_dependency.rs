//! The job `frozen-dependency` of `check.yml`: checkout, detect (reads only), revision, toolchain, cache keyed by exactly the revision, install on a miss,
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
fn the_order_is_checkout_detect_revision_toolchain_cache_install_gate_and_the_refusal() {
    let w = workflow();
    let job = &w["jobs"]["frozen-dependency"];
    let steps = job["steps"].as_sequence().unwrap();
    assert_eq!(
        steps.len(),
        8,
        "checkout, detect, revision, toolchain, cache, install, gate, refusal; nothing else"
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
    assert_eq!(steps[4]["id"].as_str(), Some("cache"));
    for (i, s) in steps.iter().enumerate() {
        match i {
            2..=4 | 6 => assert_eq!(s["if"].as_str(), Some(MATCH), "step {i}"),
            5 => assert_eq!(
                s["if"].as_str(),
                Some("steps.detect.outputs.frozen-dependency == 'true' && steps.cache.outputs.cache-hit != 'true'")
            ),
            _ => assert!(s.get("if").is_none(), "step {i} has an if"),
        }
        assert!(s.get("continue-on-error").is_none(), "step {i}");
    }
    assert!(
        job.get("needs").is_none()
            && job.get("if").is_none()
            && job.get("continue-on-error").is_none()
    );
    let last = steps[7]["run"].as_str().unwrap();
    assert!(last.contains("true|false") && last.contains("exit 2"));
    assert_eq!(
        steps[7]["env"]["DECIDED"].as_str(),
        Some("${{ steps.detect.outputs.frozen-dependency }}")
    );
}

#[test]
fn the_cache_key_is_exactly_the_revision_of_the_workflow_file() {
    let w = workflow();
    let cache = &w["jobs"]["frozen-dependency"]["steps"][4];
    assert!(cache["uses"]
        .as_str()
        .unwrap()
        .starts_with("actions/cache@"));
    let key = cache["with"]["key"].as_str().unwrap();
    assert_eq!(
        key,
        "fs-release-chain-${{ runner.os }}-${{ steps.rev.outputs.rev }}"
    );
    assert!(
        cache["with"].get("restore-keys").is_none(),
        "a restore key would hand over a binary of another revision"
    );
    let rev = w["jobs"]["frozen-dependency"]["steps"][2]["run"]
        .as_str()
        .unwrap();
    assert!(rev.contains(".workflow_sha") && rev.contains("^[0-9a-f]{40}$"));
}

#[test]
fn the_install_names_the_revision_and_the_lock_and_the_gate_binds_repo_to_the_owner() {
    let w = workflow();
    let steps = w["jobs"]["frozen-dependency"]["steps"]
        .as_sequence()
        .unwrap();
    let install = steps[5]["run"].as_str().unwrap();
    assert!(
        install.contains("--rev \"$REV\"")
            && install.contains("--locked")
            && install.contains("fs-release-chain")
    );
    let gate = steps[6]["run"].as_str().unwrap();
    assert!(gate.contains("${REPO%%/*}\" = FreeSynergy-Net") && gate.contains("--repo \"$NAME\""));
    assert!(gate.contains("^[A-Za-z0-9._-]+$"));
    assert!(gate.matches("check-frozen-dependency --dir .").count() == 2);
    let all = serde_norway::to_string(&w["jobs"]["frozen-dependency"]["steps"]).unwrap();
    assert!(
        !all.contains("GITHUB_ENV") && !all.contains("GITHUB_PATH") && !all.contains("inputs."),
        "{all}"
    );
}
