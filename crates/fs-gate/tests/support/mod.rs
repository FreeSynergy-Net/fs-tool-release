//! Pattern: Object Mother (fixture checkouts and the data the gate tests run with).

// each test binary uses a part of these
#![allow(dead_code)]

use std::fs;

use fs_gate::audit::{Audit, Judged};
use fs_gate::check::{Check, Inspection};
use fs_gate::contracts::Contracts;
use fs_gate::names::{CheckId, ProfileName, RepoId, RepoName};
use fs_gate::profile::{Profile, Profiles};
use fs_gate::registry;
use fs_gate::report::Report;
use fs_gate::stock::Stock;
use fs_gate::subject::Repo;
use tempfile::TempDir;

pub const CONTRACTS: &str = r#"
interfaces = ["fs-interfaces"]
[[contract]]
crate = "fs-interfaces"
trait = "ModuleRead"
kit = { crate = "fs-kit", entry = "conformance::read" }
"#;

pub const PROFILES: &str = r#"
[[profile]]
name = "report"
warn = ["extends", "kit-run", "bare-primitive", "pattern-line", "one-decision-place", "decision-shape"]
[profile.allow]
bare-primitive = ["len", "index"]
one-decision-place = ["Skipped*"]
decision-shape = ["Count::allows->", "can_go_back"]
[[profile]]
name = "strict"
block = ["extends", "pattern-line"]
"#;

/// A checkout out of (path, content) pairs.
pub fn checkout(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

/// One library crate `x` with this lib.rs.
pub fn one_crate(lib: &str) -> TempDir {
    checkout(&[
        ("Cargo.toml", "[package]\nname = \"x\"\n"),
        ("src/lib.rs", lib),
    ])
}

pub fn read(dir: &TempDir, id: u64) -> Repo {
    Repo::read(dir.path(), RepoId(id), RepoName("o/x".into())).unwrap()
}

pub fn checks() -> Vec<Box<dyn Check>> {
    registry::all(&Contracts::parse(CONTRACTS).unwrap())
}

pub fn ids() -> Vec<CheckId> {
    registry::ids(&checks())
}

pub fn check(name: &str) -> Box<dyn Check> {
    checks()
        .into_iter()
        .find(|c| c.id().text() == name)
        .unwrap()
}

pub fn profile(name: &str) -> Profile {
    let all = Profiles::parse(PROFILES, &ids()).unwrap();
    all.named(&ProfileName(name.into())).unwrap().clone()
}

/// The items a check finds under the profile `report`.
pub fn items(name: &str, repo: &Repo) -> Vec<String> {
    let id = check(name).id();
    match check(name).inspect(repo, &profile("report").allowed(id)) {
        Inspection::Looked(f) => f.0.into_iter().map(|f| f.place.item.0).collect(),
        Inspection::CouldNot(why) => panic!("{}", why.0),
    }
}

pub fn judge(repo: &Repo, name: &str, profile_name: &str, stock: &Stock) -> (Judged, Report) {
    let profile = profile(profile_name);
    let audit = Audit::new(repo, &profile, stock);
    let judged = audit.run(check(name).as_ref());
    (judged, audit.into_report())
}
