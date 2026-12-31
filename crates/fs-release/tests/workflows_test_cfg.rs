//! The per-repo test cfg (`data/test-cfg.toml`, `scripts/test-cfg-gate.sh`): the cfg is on in the test leg of the gates only, so no release, package, artifact,
//! semver or doc workflow or action may set `RUSTFLAGS` or a `--cfg`, no workflow may carry a `RUSTFLAGS` in an `env:` of its top level or of a job, and the data
//! file is a closed list (valid names, no repeats, repos of the organisation).
//! Pattern: Specification (one test per promise).

use std::fs;
use std::path::{Path, PathBuf};

use serde_norway::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).expect("dir") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn release_like(p: &Path) -> bool {
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let dir = p
        .parent()
        .and_then(|d| d.file_name())
        .and_then(|n| n.to_str());
    if dir == Some("workflows") {
        return name.starts_with("release")
            || name.starts_with("_release")
            || name.contains("package");
    }
    // actions/<name>/action.yml
    let action = dir.unwrap_or_default();
    action.starts_with("package")
        || [
            "library-release",
            "draft-release",
            "semver-baseline",
            "sbom",
        ]
        .contains(&action)
}

#[test]
fn no_release_package_or_semver_workflow_or_action_sets_rustflags_or_a_cfg() {
    let mut all = Vec::new();
    files(&root().join(".github/workflows"), &mut all);
    files(&root().join("actions"), &mut all);
    let checked: Vec<&PathBuf> = all.iter().filter(|p| release_like(p)).collect();
    assert!(checked.len() >= 5, "the scan found its files: {checked:?}");
    for p in checked {
        let text = fs::read_to_string(p).unwrap_or_default();
        for bad in ["RUSTFLAGS", "--cfg", "fs_os_fake", "FS_TEST_CFG"] {
            assert!(!text.contains(bad), "{} names {bad}", p.display());
        }
    }
}

#[test]
fn no_workflow_sets_rustflags_in_an_env_of_its_top_level_or_of_a_job() {
    let mut all = Vec::new();
    files(&root().join(".github/workflows"), &mut all);
    for p in all
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e == "yml"))
    {
        let doc: Value =
            serde_norway::from_str(&fs::read_to_string(p).expect("read")).expect("yaml");
        let mut envs = vec![doc["env"].clone()];
        if let Some(jobs) = doc["jobs"].as_mapping() {
            envs.extend(jobs.values().map(|j| j["env"].clone()));
        }
        for env in envs {
            if let Some(m) = env.as_mapping() {
                for k in m.keys().filter_map(Value::as_str) {
                    assert!(
                        !k.contains("RUSTFLAGS"),
                        "{} sets {k} in an env: the cfg would reach every leg",
                        p.display()
                    );
                }
            }
        }
    }
}

#[test]
fn the_data_file_is_a_closed_list_of_valid_unique_names_and_repos_of_the_organisation() {
    let text = fs::read_to_string(root().join("data/test-cfg.toml")).expect("data");
    let doc: toml::Table = text.parse().expect("toml");
    let list = doc["cfg"].as_array().expect("[[cfg]]");
    assert_ne!(list.len(), 0);
    let mut seen = Vec::new();
    for c in list {
        let name = c["name"].as_str().expect("name");
        assert!(
            name.len() <= 64
                && name.starts_with(|ch: char| ch.is_ascii_lowercase())
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'),
            "valid name: {name}"
        );
        assert!(!seen.contains(&name), "repeated name {name}");
        seen.push(name);
        let repos = c["repos"].as_array().expect("repos");
        assert_ne!(repos.len(), 0, "{name} lists no repo");
        for r in repos {
            let r = r.as_str().expect("repo");
            assert!(r.starts_with("FreeSynergy-Net/"), "{r}");
        }
    }
    assert!(seen.contains(&"fs_os_fake"));
}
