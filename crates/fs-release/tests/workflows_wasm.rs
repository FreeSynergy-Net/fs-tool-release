//! The job `wasm` of `check.yml`: its own job like `verifier-mint`, no input of the caller reaches the command; the order is checkout, `detect` (reads only: the data of the revision of the workflow file), and the toolchain with the wasm32 target, the install and the gate only on a match; the last step refuses an unanswered detect.

use std::fs;
use std::path::Path;

use serde_norway::Value;

const MATCH: &str = "steps.detect.outputs.wasm == 'true'";

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> &Vec<Value> {
    w["jobs"]["wasm"]["steps"].as_sequence().unwrap()
}

#[test]
fn the_order_is_checkout_detect_then_toolchain_install_and_gate_only_on_a_match_then_the_refusal_of_a_skip(
) {
    let w = workflow();
    let job = &w["jobs"]["wasm"];
    assert!(job.is_mapping(), "job wasm");
    let steps = steps(&w);
    assert_eq!(
        steps.len(),
        6,
        "checkout, detect, toolchain, install, gate, refusal of a skip; nothing else"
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
    let tc = &steps[2];
    assert!(tc["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/setup-rust@"));
    assert_eq!(tc["with"]["toolchain"].as_str(), Some("pinned"));
    assert_eq!(
        tc["with"]["targets"].as_str(),
        Some("wasm32-unknown-unknown")
    );
    assert_eq!(tc["with"]["cache"].as_str(), Some("false"));
    // the install is the action tool-bin: the attested prebuilt binary of the revision of this workflow file, a source build only when the revision has none
    let install = &steps[3];
    assert!(install["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"));
    assert_eq!(install["with"]["crate"].as_str(), Some("fs-tool-ci"));
    assert_eq!(
        install["with"]["root"].as_str(),
        Some("${{ runner.temp }}/fspw")
    );
    assert_eq!(
        install["with"]["job-json"].as_str(),
        Some("${{ toJSON(job) }}")
    );
    // the gate: the installed binary, the repo from the context, nothing from the caller
    let call = steps[4]["run"].as_str().unwrap();
    assert_eq!(
        call,
        "\"$RUNNER_TEMP/fspw/bin/fs-ci\" wasm-check --repo \"${REPO##*/}\" --dir ."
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
        steps[5]["env"]["WASM"].as_str(),
        Some("${{ steps.detect.outputs.wasm }}")
    );
}

#[test]
fn detect_reads_the_data_of_the_workflow_revision_and_the_exit_code_of_grep_decides() {
    let w = workflow();
    let detect = steps(&w)[1]["run"].as_str().unwrap();
    assert!(detect.contains("job.workflow_sha") || detect.contains(".workflow_sha"));
    assert!(detect.contains(
        "raw.githubusercontent.com/FreeSynergy-Net/fs-tool-release/$REV/data/wasm-crates.toml"
    ));
    assert!(detect.contains("curl -fsS"));
    assert!(!detect.contains("grep -qs"));
    assert!(detect.contains("0) echo \"wasm=true\" >> \"$GITHUB_OUTPUT\""));
    assert!(detect.contains("1) echo \"wasm=false\" >> \"$GITHUB_OUTPUT\""));
    assert!(detect.contains("*) echo \"::error::") && detect.contains("exit 2"));
    assert!(
        detect.contains("^[A-Za-z0-9._-]+$"),
        "the name is checked before it is grepped"
    );
    let all = serde_norway::to_string(&w["jobs"]["wasm"]).unwrap();
    assert!(
        !all.contains("GITHUB_ENV") && !all.contains("GITHUB_PATH"),
        "{all}"
    );
    assert_eq!(all.matches("inputs.").count(), 1, "only the runner: {all}");
    assert!(all.contains("inputs.runs-on"));
    for s in steps(&w) {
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
fn the_tool_ci_ratchets_the_wasm_list_against_origin_main() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/branch-ci.yml");
    let text = fs::read_to_string(p).unwrap();
    assert!(
        text.contains("wasm-check --repo fs-tool-release --base \"$RUNNER_TEMP/wasm-base.toml\"")
    );
    assert!(text.contains("wasm-ratchet ${{ steps.wasm-ratchet.outcome }}"));
}
