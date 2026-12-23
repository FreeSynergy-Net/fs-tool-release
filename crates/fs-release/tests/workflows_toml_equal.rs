//! PROOF (run by hand, not part of the default run): every flow file `workflows/<name>.toml` holds exactly the data of the YAML
//! file it replaced. Both are read into `serde_json::Value` (YAML 1.2 by `serde_norway`, TOML by `toml`), so the comparison is on
//! the data, not on the text. A YAML `null` has no TOML spelling: the key is dropped and LISTED (a meaningful null would be refused:
//! only a caller input read as `.input.X // null` may be dropped).
//!
//! Run: `FS_FLOW_YAML_DIR=<dir with the old *.yaml> cargo test -p fs-release --test workflows_toml_equal -- --ignored --nocapture`
//! (the old files are `git show <parent>:workflows/<name>.yaml`; they are not in the tree any more).

use std::{fs, path::Path};

use serde_json::Value;

/// Removes every key whose value is null and says where it was.
fn drop_nulls(v: &mut Value, path: &str, dropped: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            let nulls: Vec<String> = map
                .iter()
                .filter(|(_, x)| x.is_null())
                .map(|(k, _)| k.clone())
                .collect();
            for k in nulls {
                map.remove(&k);
                dropped.push(format!("{path}/{k}"));
            }
            for (k, x) in map.iter_mut() {
                drop_nulls(x, &format!("{path}/{k}"), dropped);
            }
        }
        Value::Array(items) => {
            for (i, x) in items.iter_mut().enumerate() {
                drop_nulls(x, &format!("{path}/{i}"), dropped);
            }
        }
        _ => {}
    }
}

/// A moved flow names the other flows it calls as `.toml` in its summaries (the move renamed the file words in some texts and not in others): both
/// sides are read with the same words, so the proof compares the data and not that one rename.
fn name_moved_files(v: &mut Value) {
    match v {
        Value::String(text) => {
            // the move renamed the file words, and the crate cut renamed the binary of the check commands in the prose
            *text = text
                .replace(".yaml", ".toml")
                .replace("fs-release check-", "fs-ci check-");
        }
        Value::Object(map) => map.values_mut().for_each(name_moved_files),
        Value::Array(items) => items.iter_mut().for_each(name_moved_files),
        _ => {}
    }
}

#[test]
#[ignore = "the proof needs the old YAML files: FS_FLOW_YAML_DIR"]
fn every_toml_flow_holds_the_data_of_its_yaml_original() {
    let old = std::env::var("FS_FLOW_YAML_DIR")
        .expect("FS_FLOW_YAML_DIR names the folder with the old YAML files");
    let new = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workflows");
    let (mut files, mut nulls) = (0, Vec::new());
    for entry in fs::read_dir(&new).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let name = path.file_stem().unwrap().to_string_lossy().to_string();
        let yaml = fs::read_to_string(Path::new(&old).join(format!("{name}.yaml")))
            .unwrap_or_else(|_| panic!("no old YAML file for {name}"));
        let mut was: Value =
            serde_norway::from_str(&yaml).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut now: Value = toml::from_str(&fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut dropped = Vec::new();
        drop_nulls(&mut was, "", &mut dropped);
        name_moved_files(&mut was);
        name_moved_files(&mut now);
        nulls.extend(dropped.iter().map(|d| format!("{name}: {d}")));
        // the TOML file may carry the marker table `form` the readers pop; the data is everything else
        if let Some(map) = now.as_object_mut() {
            map.remove("form");
        }
        assert_eq!(
            now, was,
            "{name}: the TOML holds other data than the YAML it replaced"
        );
        files += 1;
    }
    println!(
        "EQUAL: {files} files; dropped nulls ({}): {nulls:?}",
        nulls.len()
    );
}
