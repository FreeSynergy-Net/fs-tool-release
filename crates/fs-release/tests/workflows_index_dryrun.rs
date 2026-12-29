//! The workflow `index-dryrun.yml`: the dry run of the index for one tag builds the code of any org repo, so it keeps no cache, starts only by hand on main, reads only,
//! and passes its three inputs through env (never into the shell text).
//! Pattern: Specification (one test per promise of the workflow header).

use std::fs;
use std::path::Path;

use serde_norway::Value;

fn workflow() -> Value {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/index-dryrun.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> &Vec<Value> {
    w["jobs"]["dryrun"]["steps"].as_sequence().unwrap()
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
    let on = &w["on"];
    let triggers = on.as_mapping().unwrap();
    assert_eq!(triggers.len(), 1, "workflow_dispatch and nothing else");
    assert!(triggers.contains_key("workflow_dispatch"));
    assert_eq!(
        w["jobs"]["dryrun"]["if"].as_str(),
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
fn the_registry_input_is_a_choice_of_new_or_old_and_reaches_the_script_by_env() {
    let w = workflow();
    let input = &w["on"]["workflow_dispatch"]["inputs"]["registry"];
    assert_eq!(input["type"].as_str(), Some("choice"));
    let options: Vec<&str> = input["options"]
        .as_sequence()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(options, ["new", "old"]);
    let dry = steps(&w)
        .iter()
        .find(|s| s["name"].as_str().is_some_and(|n| n.starts_with("Dry run")))
        .expect("the dry run step");
    assert_eq!(
        dry["env"]["FS_REGISTRY_MODE"].as_str(),
        Some("${{ inputs.registry }}")
    );
}
