//! Shared helpers of the levels tests: a checkout made of files, a manifest, the findings as (crate, kind, target).

#![allow(dead_code)]

use std::fs;

use fs_tool_ci::levels::{findings, Data, Kind};
use fs_tool_ci::repo_graph::Data as Graph;

pub type Hit = (String, Kind, String);

pub fn checkout(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for (name, text) in files {
        let p = d.path().join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    d
}

pub fn manifest(name: &str, deps: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n[dependencies]\n{deps}")
}

pub fn found(repo: &str, files: &[(&str, &str)]) -> Vec<Hit> {
    let d = checkout(files);
    findings(
        &Data::shipped().unwrap(),
        &Graph::shipped().unwrap(),
        repo,
        d.path(),
    )
    .unwrap()
    .into_iter()
    .map(|f| (f.krate, f.kind, f.target))
    .collect()
}

pub fn word(krate: &str, kind: Kind, target: &str) -> Hit {
    (krate.into(), kind, target.into())
}
