//! The job `verifier-mint` of `check.yml`: its own job like `program-code`, no input of the caller to loosen it; the order is checkout, `detect` (only reads), and the toolchain, the install and the gate only on a match; a skipped gate never looks like a pass.

use std::fs;
use std::path::Path;

use serde_norway::Value;

const MATCH: &str = "steps.detect.outputs.signing == 'true'";

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> &Vec<Value> {
    w["jobs"]["verifier-mint"]["steps"].as_sequence().unwrap()
}

#[test]
fn the_order_is_checkout_detect_then_toolchain_install_and_gate_only_on_a_match_then_the_refusal_of_a_skip(
) {
    let w = workflow();
    let job = &w["jobs"]["verifier-mint"];
    assert!(job.is_mapping(), "job verifier-mint");
    let steps = steps(&w);
    assert_eq!(
        steps.len(),
        6,
        "checkout, detect, toolchain, install, gate, refusal of a skip; nothing else"
    );
    // 1 checkout without credentials, 2 detect (reads only)
    assert!(steps[0]["uses"]
        .as_str()
        .unwrap()
        .starts_with("actions/checkout@"));
    assert_eq!(
        steps[0]["with"]["persist-credentials"].as_bool(),
        Some(false)
    );
    assert_eq!(steps[1]["id"].as_str(), Some("detect"));
    // 3 the pinned toolchain, fixed by setup-rust through the environment (no toolchain file of the caller is read), only on a match
    let tc = &steps[2];
    assert!(tc["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/setup-rust@"));
    assert_eq!(tc["with"]["toolchain"].as_str(), Some("pinned"));
    assert_eq!(tc["with"]["cache"].as_str(), Some("false"));
    // 4 the install is the action tool-bin: the attested prebuilt binary of the revision of this workflow file, a source build only when the revision has none; only on a match
    let install = &steps[3];
    assert!(install["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"));
    assert_eq!(install["with"]["crate"].as_str(), Some("fs-tool-ci"));
    assert_eq!(
        install["with"]["job-json"].as_str(),
        Some("${{ toJSON(job) }}")
    );
    // 5 the gate: the installed binary, the profile fixed in the workflow file, the repo from the context
    let call = steps[4]["run"].as_str().unwrap();
    assert!(call.contains("\"$RUNNER_TEMP/fspc/bin/fs-ci\" gate . --repo-id \"$REPO_ID\" --repo \"$REPO\" --profile signing"));
    // exactly the three steps after `detect` carry an `if`, and it is the one on the output of `detect`; no other step has one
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
    // 6 a job in which `detect` gave no answer is red: a skipped gate must never look like a pass
    let last = steps[5]["run"].as_str().unwrap();
    assert!(last.contains("true|false") && last.contains("exit 2"));
    assert_eq!(
        steps[5]["env"]["SIGNING"].as_str(),
        Some("${{ steps.detect.outputs.signing }}")
    );
}

#[test]
fn detect_reads_only_and_the_exit_code_of_grep_decides_and_nothing_writes_the_environment() {
    let w = workflow();
    let steps = steps(&w);
    let detect = steps[1]["run"].as_str().unwrap();
    assert!(detect.contains(
        "grep -rq --include=Cargo.toml --include=Cargo.lock 'fs-kernel-signing' . || rc=$?"
    ));
    // `-s` would hide an unreadable file; an exit other than 0 and 1 is an error, never "not a signing repo"
    assert!(!detect.contains("grep -rqs"));
    assert!(detect.contains("0) echo \"signing=true\" >> \"$GITHUB_OUTPUT\""));
    assert!(detect.contains("1) echo \"signing=false\" >> \"$GITHUB_OUTPUT\""));
    assert!(detect.contains("*) echo \"::error::") && detect.contains("exit 2"));
    // no step runs a script or an action of the caller, and nothing writes GITHUB_ENV or GITHUB_PATH
    let all = serde_norway::to_string(&w["jobs"]["verifier-mint"]).unwrap();
    assert!(
        !all.contains("GITHUB_ENV") && !all.contains("GITHUB_PATH"),
        "{all}"
    );
    assert!(
        !all.contains("RUSTUP_TOOLCHAIN") && !all.contains("stable"),
        "{all}"
    );
    for s in steps {
        if let Some(u) = s.get("uses").and_then(Value::as_str) {
            assert!(
                u.starts_with("actions/checkout@")
                    || u.starts_with("FreeSynergy-Net/fs-tool-release/actions/setup-rust@")
                    || u.starts_with("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"),
                "{u}"
            );
        }
    }
}

#[test]
fn no_input_can_loosen_it_and_the_profile_blocks_only_the_sealed_check() {
    let w = workflow();
    let text = serde_norway::to_string(&w["jobs"]["verifier-mint"]).unwrap();
    assert_eq!(text.matches("inputs.").count(), 1, "{text}");
    assert!(text.contains("inputs.runs-on"));
    let inputs = w["on"]["workflow_call"]["inputs"].as_mapping().unwrap();
    for k in inputs.keys() {
        let k = k.as_str().unwrap();
        assert!(
            !k.contains("verifier") && !k.contains("mint") && !k.contains("signing"),
            "{k}"
        );
    }
    let profiles = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/gate-profiles.toml"),
    )
    .unwrap();
    let table: toml::Table = profiles.parse().unwrap();
    let signing = table["profile"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"].as_str() == Some("signing"))
        .expect("profile signing");
    assert_eq!(signing["block"].as_array().unwrap().len(), 1);
    assert_eq!(signing["block"][0].as_str(), Some("sealed-constructor"));
    assert_eq!(signing["warn"].as_array().unwrap().len(), 0);
    assert!(
        signing.get("allow").is_none(),
        "nothing is excused in the signing profile"
    );
}
