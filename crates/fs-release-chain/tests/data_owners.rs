//! Test of `data/data-owners.toml`: one owner for every data file of the tool, and no crate of one repo reads what the other repo owns (split step 1).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const CI: &str = "fs-tool-ci";
const RELEASE: &str = "fs-tool-release";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn table() -> toml::Table {
    let text = fs::read_to_string(root().join("data/data-owners.toml")).unwrap();
    text.parse().unwrap()
}

/// name -> (owner, shared)
fn files(t: &toml::Table) -> BTreeMap<String, (String, bool)> {
    let mut all = BTreeMap::new();
    for f in t["file"].as_array().unwrap() {
        let name = f["name"].as_str().unwrap().to_string();
        let owner = f["owner"].as_str().unwrap().to_string();
        let shared = f.get("shared").and_then(toml::Value::as_bool) == Some(true);
        assert!(
            all.insert(name.clone(), (owner, shared)).is_none(),
            "{name} is listed twice"
        );
    }
    all
}

/// crate -> side
fn sides(t: &toml::Table) -> BTreeMap<String, String> {
    let mut all = BTreeMap::new();
    for (side, names) in t["crates"].as_table().unwrap() {
        for n in names.as_array().unwrap() {
            assert!(
                all.insert(n.as_str().unwrap().to_string(), side.clone())
                    .is_none(),
                "{n} has two sides"
            );
        }
    }
    all
}

fn rust_text(dir: &Path) -> String {
    let mut text = String::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            text.push_str(&rust_text(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            text.push_str(&fs::read_to_string(&path).unwrap());
        }
    }
    text
}

#[test]
fn every_data_file_has_one_entry_and_every_entry_a_file() {
    let t = table();
    let listed: BTreeSet<String> = files(&t).into_keys().collect();
    let present: BTreeSet<String> = fs::read_dir(root().join("data"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n != "data-owners.toml")
        .collect();
    assert_eq!(listed, present, "left: listed, right: present");
    for (name, (owner, _)) in files(&t) {
        assert!(owner == CI || owner == RELEASE, "{name}: owner {owner}");
    }
}

#[test]
fn every_crate_has_a_side() {
    let t = table();
    let sides = sides(&t);
    for entry in fs::read_dir(root().join("crates")).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        assert!(
            sides.contains_key(&name),
            "crate {name} has no side in data/data-owners.toml"
        );
    }
    for side in sides.values() {
        assert!([CI, RELEASE, "lib"].contains(&side.as_str()), "{side}");
    }
}

#[test]
fn no_crate_of_one_repo_reads_what_the_other_owns() {
    let t = table();
    let (files, sides) = (files(&t), sides(&t));
    let mut bad = Vec::new();
    for (name, (owner, shared)) in &files {
        let mut readers = BTreeSet::new();
        for (krate, side) in &sides {
            let src = root().join("crates").join(krate).join("src");
            if src.is_dir() && rust_text(&src).contains(name.as_str()) {
                readers.insert((krate.clone(), side.clone()));
            }
        }
        let on = |side: &str| readers.iter().any(|(_, s)| s == side);
        if on(CI) && on(RELEASE) && !shared {
            bad.push(format!(
                "{name}: read by crates of both repos but not shared: {readers:?}"
            ));
        }
        if owner == RELEASE && on(CI) {
            bad.push(format!(
                "{name}: owned by {RELEASE} but read by a crate of {CI}: {readers:?}"
            ));
        }
        if owner == CI && on(RELEASE) && !shared {
            bad.push(format!("{name}: owned by {CI}, read by a crate of {RELEASE}, not marked shared: {readers:?}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_shared_file_is_owned_by_the_ci_repo() {
    let t = table();
    for (name, (owner, shared)) in files(&t) {
        assert!(
            !shared || owner == CI,
            "{name}: a shared file is owned by {CI}"
        );
    }
}
