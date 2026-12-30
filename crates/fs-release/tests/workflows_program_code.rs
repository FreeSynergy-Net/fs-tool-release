//! The job `program-code` of `check.yml`: its own job like `identity`, no input of the caller to loosen it, no code of the caller before it.

use std::fs;
use std::path::Path;

use serde_norway::Value;

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn the_job_installs_before_the_checkout_from_a_neutral_folder_with_an_explicit_toolchain() {
    let w = workflow();
    let job = &w["jobs"]["program-code"];
    assert!(job.is_mapping(), "job program-code");
    let steps = job["steps"].as_sequence().unwrap();
    assert_eq!(
        steps.len(),
        4,
        "toolchain, install, checkout, call; nothing else"
    );
    // M1: the pinned toolchain (the one RUST_VERSION of fs-release, fixed by setup-rust through the environment) comes FIRST, then the install, both before any file of the caller exists;
    // the install runs in the runner temp folder
    let tc = &steps[0];
    assert!(tc["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/setup-rust@"));
    assert_eq!(tc["with"]["toolchain"].as_str(), Some("pinned"));
    assert_eq!(tc["with"]["cache"].as_str(), Some("false"));
    // the install is the action tool-bin: the attested prebuilt binary of the revision of this workflow file, a source build only when the revision has none (its own self test: scripts/test_tool_bin.sh)
    let install = &steps[1];
    assert!(install["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/tool-bin@"));
    assert_eq!(install["with"]["crate"].as_str(), Some("fs-tool-ci"));
    assert_eq!(
        install["with"]["root"].as_str(),
        Some("${{ runner.temp }}/fspc")
    );
    // no own toolchain choice in the job (the scanner of tests/packaging/gates.sh refuses `stable` and RUSTUP_TOOLCHAIN in a step): the pin is setup-rust's
    let all = serde_norway::to_string(job).unwrap();
    assert!(
        !all.contains("RUSTUP_TOOLCHAIN") && !all.contains("stable"),
        "{all}"
    );
    // the context `job` is not allowed in the env of a job (actionlint): it is given in the `with` of the STEP, like the other jobs of check.yml
    assert_eq!(
        install["with"]["job-json"].as_str(),
        Some("${{ toJSON(job) }}")
    );
    assert!(
        job["env"].get("JOB").is_none(),
        "no job context in the job env"
    );
    assert!(steps[2]["uses"]
        .as_str()
        .unwrap()
        .starts_with("actions/checkout@"));
    // the call runs the installed binary and takes no input
    let call = steps[3]["run"].as_str().unwrap();
    assert!(call.contains("check-program-code . --repo-id \"$REPO_ID\" --repo \"$REPO\""));
    assert!(call.contains("$RUNNER_TEMP/fspc/bin/fs-ci"));
    assert!(
        !call.contains("inputs.")
            && !serde_norway::to_string(install)
                .unwrap()
                .contains("inputs."),
        "no input in the commands"
    );
    assert!(
        job.get("needs").is_none()
            && job.get("if").is_none()
            && job.get("continue-on-error").is_none()
    );
    for s in steps {
        assert!(s.get("continue-on-error").is_none() && s.get("if").is_none());
    }
}

#[test]
fn no_input_can_loosen_it() {
    let w = workflow();
    let text = serde_norway::to_string(&w["jobs"]["program-code"]).unwrap();
    // the only input the job reads is the runner label, like `identity`
    assert_eq!(text.matches("inputs.").count(), 1, "{text}");
    assert!(text.contains("inputs.runs-on"));
    let inputs = w["on"]["workflow_call"]["inputs"].as_mapping().unwrap();
    for k in inputs.keys() {
        let k = k.as_str().unwrap();
        assert!(
            !k.contains("program-code") && !k.contains("program_code"),
            "{k}"
        );
    }
    let jobs = w["jobs"].as_mapping().unwrap();
    let names: Vec<&str> = jobs.keys().filter_map(Value::as_str).collect();
    assert!(names.contains(&"identity") && names.contains(&"program-code"));
}

#[test]
fn the_ratchet_step_is_in_the_branch_ci() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/branch-ci.yml");
    let t = fs::read_to_string(p).unwrap();
    assert!(t.contains("check-program-code . --list-ratchet"));
    assert!(t.contains("program-code-ratchet ${{ steps.program-code-ratchet.outcome }}"));
}
