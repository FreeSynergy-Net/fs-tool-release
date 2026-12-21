//! Test support of the child-run tests: a store with a parent run, the target rows and the small helpers.

#![allow(dead_code)]

use std::fs;

use fs_release_chain::runs::actions::{self, Shared};
use fs_release_chain::runs::children as kids;
use fs_release_chain::runs::{ChildCx, DataTargets, FileRunStore, RunRules, Verdict};
use fs_release_chain::status::words::Words;

use crate::helpers::data;
use crate::support::SLUG;

pub const SCRATCH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tmp");
pub const PARENT: &str = "fs-demo-unreviewed-feat";
pub const HEAD: &str = "abcdef1234";
pub const OTHER: &str = "1234567abc";

pub struct Setup {
    pub tmp: tempfile::TempDir,
    pub rules: RunRules,
    pub words: Words,
    pub store: FileRunStore,
    pub targets: DataTargets,
}

impl Setup {
    pub fn with(targets: &str) -> Setup {
        let tmp = tempfile::tempdir_in(SCRATCH).unwrap();
        let wf = tmp.path().join("workflows");
        fs::create_dir_all(&wf).unwrap();
        fs::write(wf.join("build.yaml"), "x: 1\n").unwrap();
        let s = Setup {
            rules: RunRules::parse(&data("runs.toml")).unwrap(),
            words: Words::parse(&data("build-status-words.toml"), "en").unwrap(),
            store: FileRunStore::new(tmp.path().join("runs")),
            targets: DataTargets::parse(targets).unwrap(),
            tmp,
        };
        let sh = s.shared();
        actions::start(&sh, "build", SLUG, "unreviewed/feat", None).unwrap();
        s
    }

    pub fn new() -> Setup {
        Setup::with(&data("run-targets.toml"))
    }

    pub fn shared(&self) -> Shared<'_> {
        Shared {
            rules: &self.rules,
            store: &self.store,
            words: &self.words,
            release_dir: self.tmp.path(),
        }
    }
}

pub fn key<T>(r: Result<T, fs_release_chain::runs::RunError>) -> Result<(), &'static str> {
    r.map(|_| ()).map_err(|e| e.key())
}

pub fn depends_on(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

pub fn result(cx: &ChildCx, id: &str, head: &str, verdict: Verdict) {
    kids::result(cx, id, head, verdict, None).unwrap();
}
