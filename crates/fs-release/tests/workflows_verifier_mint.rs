//! The job `verifier-mint` of `check.yml`: its own job like `program-code`, no input of the caller to loosen it, no code of the caller before it, and the gate runs with the profile `signing` only in a repo whose lock reaches fs-kernel-signing.

use std::fs;
use std::path::Path;

use serde_norway::Value;

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/check.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn the_job_installs_before_the_checkout_and_the_call_uses_the_installed_binary_and_the_signing_profile(
) {
    let w = workflow();
    let job = &w["jobs"]["verifier-mint"];
    assert!(job.is_mapping(), "job verifier-mint");
    let steps = job["steps"].as_sequence().unwrap();
    assert_eq!(
        steps.len(),
        4,
        "toolchain, install, checkout, call; nothing else"
    );
    let tc = &steps[0];
    assert!(tc["uses"]
        .as_str()
        .unwrap()
        .starts_with("FreeSynergy-Net/fs-tool-release/actions/setup-rust@"));
    assert_eq!(tc["with"]["toolchain"].as_str(), Some("pinned"));
    assert_eq!(tc["with"]["cache"].as_str(), Some("false"));
    let install = &steps[1];
    let run = install["run"].as_str().unwrap();
    assert!(run.contains("cargo install --git https://github.com/FreeSynergy-Net/fs-tool-release --rev \"$REV\" --locked"));
    assert_eq!(
        install["working-directory"].as_str(),
        Some("${{ runner.temp }}")
    );
    assert_eq!(install["env"]["JOB"].as_str(), Some("${{ toJSON(job) }}"));
    assert!(job["env"].get("JOB").is_none());
    assert!(steps[2]["uses"]
        .as_str()
        .unwrap()
        .starts_with("actions/checkout@"));
    // the call: the installed binary, the profile fixed in the workflow file, the repo from the context
    let call = steps[3]["run"].as_str().unwrap();
    assert!(call.contains("\"$RUNNER_TEMP/fspc/bin/fs-ci\" gate . --repo-id \"$REPO_ID\" --repo \"$REPO\" --profile signing"));
    // the decision "is this a signing repo" is made in the shell, never by an `if` that could skip the job
    assert!(call.contains(
        "grep -rq --include=Cargo.toml --include=Cargo.lock 'fs-kernel-signing' . || rc=$?"
    ));
    assert!(call.contains("not a signing repo"));
    // a grep that fails (exit 2) is an ERROR, never "not a signing repo", and `-s` does not hide it
    assert!(!call.contains("grep -rqs"));
    assert!(call.contains("*) echo \"::error::") && call.contains("exit 2"));
    assert!(
        call.contains("0) \"$RUNNER_TEMP/fspc/bin/fs-ci\" gate")
            && call.contains("1) echo \"not a signing repo")
    );
    assert!(!call.contains("inputs.") && !run.contains("inputs."));
    assert!(
        job.get("needs").is_none()
            && job.get("if").is_none()
            && job.get("continue-on-error").is_none()
    );
    for s in steps {
        assert!(s.get("continue-on-error").is_none() && s.get("if").is_none());
    }
    let all = serde_norway::to_string(job).unwrap();
    assert!(
        !all.contains("RUSTUP_TOOLCHAIN") && !all.contains("stable"),
        "{all}"
    );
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
