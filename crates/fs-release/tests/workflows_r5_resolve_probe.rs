//! The workflow `r5-resolve-probe.yml`: the probe resolves the manifests of any org repo against the sparse index, so it keeps no cache, starts only by hand on main, reads only,
//! and passes its input through env (never into the shell text).
//! Pattern: Specification (one test per promise of the workflow header).

use std::fs;
use std::path::Path;

use serde_norway::Value;

fn workflow() -> Value {
    let p =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/r5-resolve-probe.yml");
    serde_norway::from_str(&fs::read_to_string(p).unwrap()).unwrap()
}

fn steps(w: &Value) -> &Vec<Value> {
    w["jobs"]["probe"]["steps"].as_sequence().unwrap()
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
    let triggers = w["on"].as_mapping().unwrap();
    assert_eq!(triggers.len(), 1, "workflow_dispatch and nothing else");
    assert!(triggers.contains_key("workflow_dispatch"));
    assert_eq!(
        w["jobs"]["probe"]["if"].as_str(),
        Some("github.ref == 'refs/heads/main'")
    );
    let perms = w["permissions"].as_mapping().unwrap();
    assert_eq!(perms.len(), 1);
    assert_eq!(perms["contents"].as_str(), Some("read"));
}

#[test]
fn the_input_reaches_the_shell_only_through_env_and_no_checkout_keeps_credentials() {
    let w = workflow();
    for s in steps(&w) {
        if let Some(run) = s["run"].as_str() {
            assert!(
                !run.contains("${{"),
                "no expression inside a run text: {run}"
            );
        }
        if s["uses"]
            .as_str()
            .is_some_and(|u| u.starts_with("actions/checkout@"))
        {
            assert_eq!(s["with"]["persist-credentials"].as_bool(), Some(false));
        }
    }
}

/// Run the input check of the workflow with `repos`; whether it passed.
fn check_passes(repos: &str) -> bool {
    let w = workflow();
    let step = steps(&w)
        .iter()
        .find(|s| {
            s["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("Check the inputs"))
        })
        .expect("the input check step");
    std::process::Command::new("bash")
        .arg("-c")
        .arg(step["run"].as_str().unwrap())
        .env("REPOS", repos)
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn only_fs_repos_of_the_org_pass_the_input_check_and_at_most_10() {
    assert!(check_passes("FreeSynergy-Net/fs-lib-geo"));
    assert!(check_passes(
        "FreeSynergy-Net/fs-lib-geo FreeSynergy-Net/fs-format-rpm"
    ));
    for bad in [
        "",
        "FreeSynergy-Net/Blinc",
        "FreeSynergy-Net/fs-lib-geo FreeSynergy-Net/blinc-mirror",
        "FreeSynergy-Net/fs-x/../y",
        "FreeSynergy-Net/fs-",
        "Other/fs-lib-geo",
        "fs-lib-geo",
        "FreeSynergy-Net/fs-a;id",
    ] {
        assert!(!check_passes(bad), "{bad:?}");
    }
    let many = ["FreeSynergy-Net/fs-a"; 11].join(" ");
    assert!(!check_passes(&many));
    assert!(check_passes(&["FreeSynergy-Net/fs-a"; 10].join(" ")));
}
