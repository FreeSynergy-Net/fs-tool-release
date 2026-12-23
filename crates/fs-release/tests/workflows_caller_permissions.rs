//! Pattern: none (test). GitHub refuses a whole run at startup when a job of a called workflow asks for a permission its CALLER does not grant (found at fs-kernel-words v0.17.0
//! and fs-module-task v0.1.0: the library caller template gave actions: read + contents: write only). The tool computes what the central `release.yml` asks for (the jobs of
//! the file and of every nested `_release-*.yml` it calls) and every caller template under `examples/callers/` that calls it must grant at least that.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_norway::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn level(v: &str) -> u8 {
    match v {
        "write" => 2,
        "read" => 1,
        _ => 0,
    }
}

fn load(p: &Path) -> Value {
    serde_norway::from_str(
        &fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display())),
    )
    .unwrap()
}

/// Folds the `permissions` map of a node into `into` (the highest level per scope).
fn fold(node: &Value, into: &mut BTreeMap<String, u8>) {
    if let Some(m) = node["permissions"].as_mapping() {
        for (k, v) in m {
            let (k, l) = (
                k.as_str().unwrap_or("?").to_string(),
                level(v.as_str().unwrap_or("")),
            );
            let e = into.entry(k).or_insert(0);
            *e = (*e).max(l);
        }
    }
}

/// What a workflow file asks for: its job permissions and those of every local reusable workflow it calls (nested).
fn asked(file: &Path, seen: &mut Vec<PathBuf>) -> BTreeMap<String, u8> {
    let mut out = BTreeMap::new();
    if seen.contains(&file.to_path_buf()) {
        return out;
    }
    seen.push(file.to_path_buf());
    let w = load(file);
    if let Some(jobs) = w["jobs"].as_mapping() {
        for (_, job) in jobs {
            fold(job, &mut out);
            if let Some(uses) = job["uses"].as_str() {
                if let Some(name) = uses.split('@').next().and_then(|u| u.rsplit('/').next()) {
                    let nested = root().join(".github/workflows").join(name);
                    if uses.contains("fs-tool-release/.github/workflows/") && nested.is_file() {
                        for (k, l) in asked(&nested, seen) {
                            let e = out.entry(k).or_insert(0);
                            *e = (*e).max(l);
                        }
                    }
                }
            }
        }
    }
    out
}

/// The problems of one caller file: the jobs that call the central release.yml and grant less than it asks for.
fn problems(caller: &Path, need: &BTreeMap<String, u8>) -> Vec<String> {
    let w = load(caller);
    let mut out = Vec::new();
    if let Some(jobs) = w["jobs"].as_mapping() {
        for (name, job) in jobs {
            if !job["uses"]
                .as_str()
                .is_some_and(|u| u.contains("fs-tool-release/.github/workflows/release.yml"))
            {
                continue;
            }
            let mut have = BTreeMap::new();
            fold(job, &mut have);
            for (scope, l) in need {
                if *l > 0 && have.get(scope).copied().unwrap_or(0) < *l {
                    out.push(format!(
                        "job {}: `{scope}` is granted {} but the callee asks for {}",
                        name.as_str().unwrap_or("?"),
                        have.get(scope).copied().unwrap_or(0),
                        l
                    ));
                }
            }
        }
    }
    out
}

#[test]
fn every_release_caller_template_grants_what_the_central_release_asks_for() {
    let need = asked(
        &root().join(".github/workflows/release.yml"),
        &mut Vec::new(),
    );
    assert!(
        need.get("id-token").copied().unwrap_or(0) == 2,
        "release.yml asks for id-token: write: {need:?}"
    );
    let mut checked = 0;
    for entry in fs::read_dir(root().join("examples/callers"))
        .unwrap()
        .flatten()
    {
        let p = entry.path();
        if p.extension().is_some_and(|e| e == "yml")
            && fs::read_to_string(&p)
                .unwrap()
                .contains("fs-tool-release/.github/workflows/release.yml")
        {
            checked += 1;
            assert_eq!(problems(&p, &need), Vec::<String>::new(), "{p:?}");
        }
    }
    assert!(
        checked > 0,
        "no release caller template found: the test would check nothing"
    );
}

#[test]
fn a_caller_that_grants_less_is_found() {
    let need = BTreeMap::from([("contents".to_string(), 2), ("id-token".to_string(), 2)]);
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("release.yml");
    fs::write(&p, "jobs:\n  release:\n    permissions:\n      contents: write\n    uses: FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@abc\n").unwrap();
    let found = problems(&p, &need);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("id-token"), "{found:?}");
}
