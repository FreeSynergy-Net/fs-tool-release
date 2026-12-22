//! Helpers of the landing tests: a world that is ready to be landed through the real chain files.

#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use fs_release_chain::chain::Chain;
use fs_release_chain::ctx::{Ctx, Target, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::runner;
use fs_release_chain::Outcome;

use crate::support::{git, run_json, World};

pub const OURS: &str = "FreeSynergy-Net/fs-demo";

pub fn chain_file(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../chains/{name}.chain.yaml"))
}

/// A world whose branch carries a version 0.0.9 crate, an identity gate that says green, a JA and a green CI for the head.
pub fn ready() -> (World, String) {
    ready_with(true, true)
}

/// `profile`: keep `.fs/release.toml` (false: the repo has none). `main_runs`: GitHub already shows runs ON main.
pub fn ready_with(profile: bool, main_runs: bool) -> (World, String) {
    let w = World::new();
    let work = w.work();
    fs::write(
        work.join("Cargo.toml"),
        "[package]\nname = \"demo\"\nversion = \"0.0.9\"\n",
    )
    .unwrap();
    fs::write(work.join("CHANGELOG.md"), "# Changelog\n\n## 0.0.9\n- x\n").unwrap();
    if !profile {
        git(&work, &["rm", "--quiet", ".fs/release.toml"]);
    }
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "version"]);
    let gate = w.root().join("rel/scripts/identity-check");
    fs::write(
        &gate,
        "#!/usr/bin/env bash\necho 'identity ok: 2 commit(s)'\n",
    )
    .unwrap();
    fs::set_permissions(&gate, fs::Permissions::from_mode(0o755)).unwrap();
    let sha = w.head();
    w.approve(&sha, "JA");
    // Only repos of FreeSynergy-Net count as ours: the answers of the fake `gh` for that repo.
    w.set_preapproved(&[OURS], "test-ok");
    let mut rows = vec![
        (1, "check", "unreviewed/feat", "completed", "success"),
        (4, "lint", "unreviewed/feat", "completed", "success"),
    ];
    if main_runs {
        rows.extend([
            (11, "check", "main", "completed", "success"),
            (14, "lint", "main", "completed", "success"),
        ]);
    }
    rows.push((20, "release", "v0.0.9", "completed", "success"));
    w.runs(OURS, &run_json(&sha, &rows));
    release_answer(
        &w,
        &[
            "demo.rpm",
            "demo.rpm.asc",
            "SHA256SUMS.txt",
            "SHA256SUMS.txt.asc",
        ],
    );
    (w, sha)
}

/// What the fake `gh release view` says about v0.0.9: published, with these files.
pub fn release_answer(w: &World, files: &[&str]) {
    let assets: Vec<String> = files
        .iter()
        .map(|f| format!("{{\"name\":\"{f}\"}}"))
        .collect();
    let text = format!("{{\"isDraft\":false,\"assets\":[{}]}}", assets.join(","));
    let name = format!("release-{}-v0.0.9.json", OURS.replace('/', "_"));
    fs::write(w.fake().join(name), text).unwrap();
}

pub fn target(w: &World, sha: &str, first: bool) -> Target {
    let mut t = w.target();
    t.slug = OURS.into();
    t.head = Some(sha.to_string());
    t.first_chain_ok = first;
    t
}

pub fn run(w: &World, t: Target, reach: Reach, file: &str) -> (Outcome, Ledger) {
    let calls = Chain::load(&chain_file(file)).unwrap().calls();
    let runner = w.runner();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let ctx = Ctx::new(t, reach, Timing::standard(), &runner, &w.clock);
    let o = runner::execute_calls(&ctx, &ledger, &calls);
    (o, ledger)
}
