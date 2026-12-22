//! Pattern: none (test support: the fixtures of the `semver-skip` tests, a world with a baseline in the registry and a source that has the opt-in feature `xcap`).

#![allow(dead_code)] // each test file uses a part

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fs_crate_index::ci_job::GitHubApi;
use fs_crate_index::waiver::Waiver;
use fs_crate_index::{
    apply, gate_skipping, parse_allow_file, scan, Outcome, SemverArgs, SemverSkip, SkipRun,
};

use crate::support::{ok, run, World};

pub struct Api(pub HashMap<String, String>);

impl GitHubApi for Api {
    fn get(&self, path: &str) -> anyhow::Result<String> {
        let key = path.split('?').next().unwrap();
        anyhow::ensure!(
            !key.ends_with("/runs") || path.contains("head_sha=abc"),
            "runs of any commit are not what K3 asks for"
        );
        self.0
            .get(key)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("boom"))
    }
}

pub fn api(conclusion: &str) -> Api {
    Api(HashMap::from([
        (
            "repos/owner/demo/actions/runs".to_string(),
            r#"{"total_count":1,"workflow_runs":[{"id":7,"name":"check","head_branch":"v0.0.8","head_sha":"abc"}]}"#
                .to_string(),
        ),
        (
            "repos/owner/demo/actions/runs/7/jobs".to_string(),
            format!(
                r#"{{"total_count":1,"jobs":[{{"name":"all","status":"completed","conclusion":"{conclusion}"}}]}}"#
            ),
        ),
    ]))
}

pub fn skips(lines: &[&str]) -> Vec<SemverSkip> {
    let mut text = String::from("owner/demo 0.1.0 demo-base demo-lib demo-app\n");
    for l in lines {
        writeln!(
            text,
            "semver-skip {l} checked-in=owner/demo/check/all because it is checked there"
        )
        .unwrap();
    }
    parse_allow_file(&text).unwrap().skips
}

/// A fake `cargo-semver-checks`: logs its arguments; red (exit 1) unless explicit features were asked for, i.e. unless the opt-in features are NOT part of the check.
pub fn fake(w: &World, picky: bool) -> (PathBuf, PathBuf) {
    let bin = w.root.join(format!("fake-{picky}.sh"));
    let log = w.root.join(format!("args-{picky}.txt"));
    let body = if picky {
        "case \"$*\" in *--only-explicit-features*) exit 0;; esac\necho '--- failure enum_missing: x'\nexit 1\n"
    } else {
        "exit 0\n"
    };
    fs::write(
        &bin,
        format!("#!/bin/sh\necho \"$@\" >> {}\n{body}", log.display()),
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    (bin, log)
}

/// Baseline 0.1.0 in the registry; the source then gets the feature `xcap` on demo-app and demo-lib and `conf` renamed to `conf2` on demo-app.
pub fn world() -> World {
    let mut w = World::new();
    w.release("0.1.0", 42);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
    let app = w.src.join("demo-app/Cargo.toml");
    let t = fs::read_to_string(&app).unwrap();
    fs::write(&app, t.replace("conf = [", "xcap = []\nconf2 = [")).unwrap();
    let lib = w.src.join("demo-lib/Cargo.toml");
    let t = fs::read_to_string(&lib).unwrap();
    fs::write(&lib, format!("{t}\n[features]\nxcap = []\n")).unwrap();
    w
}

pub fn args(w: &mut World, pkg: &str, bin: &Path) -> SemverArgs {
    w.n += 1;
    SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: pkg.into(),
        source: w.src.clone(),
        version: None,
        semver_checks: Some(bin.to_path_buf()),
        work_dir: w.root.join(format!("sw-{}", w.n)),
        strictly_lower: false,
        require_baseline: false,
    }
}

pub struct Ctx<'a> {
    pub skips: &'a [SemverSkip],
    pub api: &'a Api,
    pub summary: Option<&'a std::path::Path>,
}

pub fn go(
    w: &mut World,
    pkg: &str,
    bin: &Path,
    c: &Ctx,
    passes: &[Waiver],
) -> anyhow::Result<Outcome> {
    let run = SkipRun {
        skips: c.skips,
        package_skips: &[],
        pointers: None,
        api: c.api,
        repo: "owner/demo",
        tag: "v0.0.8",
        commit: "abc",
        summary: c.summary,
    };
    gate_skipping(&args(w, pkg, bin), passes, Some(&run))
}

pub fn pass() -> Waiver {
    Waiver {
        krate: "demo-app".into(),
        version: "0.1.1".parse().unwrap(),
        baseline: "0.1.0".parse().unwrap(),
        lint: "enum_missing".into(),
        types: vec!["Hidden".into()],
        reason: "test".into(),
        confirmed_by: None,
    }
}
