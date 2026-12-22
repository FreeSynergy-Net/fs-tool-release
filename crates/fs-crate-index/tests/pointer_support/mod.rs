//! Pattern: none (test support: a source tree with a generated pointer member, the data of the tool and the call of the gate with a `semver-skip-package` line).

#![allow(dead_code)] // each test file uses a part

use std::fs;
use std::path::{Path, PathBuf};

use fs_crate_index::{gate_skipping, parse_allow_file, Outcome, PackageSkip, SemverArgs, SkipRun};
use fs_tool_pointer_text::{expected, PointerRules};

use crate::skip_support::{api, Api};

pub const MAP: &str = r#"
[pointer]
registry = "freesynergy"
edition = "2021"
license = "MIT OR Apache-2.0"
repository = "https://github.com/FreeSynergy-Net/{repo}"
members_dir = "crates/pointers"

[[pair]]
repo = "demo"
old = "fs-demo"
new = "fs-kernel-demo"
published = true

[[pair]]
repo = "elsewhere"
old = "fs-away"
new = "fs-kernel-away"
published = true

[[pair]]
repo = "demo"
old = "fs-unpublished"
new = "fs-kernel-demo"
"#;
pub const RETIRED: &str = "fs-demo\tfs-kernel-demo\t0.1.11\nfs-away\tfs-kernel-away\t0.1.0\nfs-unpublished\tfs-kernel-demo\t-\n";
pub const LINE: &str =
    "semver-skip-package fs-demo checked-in=owner/demo/check/all because the pointer probe checks it\n";

pub struct Tree {
    pub dir: tempfile::TempDir,
    pub rules: PointerRules,
}

impl Tree {
    pub fn root(&self) -> PathBuf {
        self.dir.path().join("src")
    }
    pub fn member(&self) -> PathBuf {
        self.root().join("crates/pointers/fs-demo")
    }
    pub fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.member().join(rel)).unwrap()
    }
    pub fn write(&self, rel: &str, text: &str) {
        fs::write(self.member().join(rel), text).unwrap();
    }
}

/// A workspace with the crate `fs-kernel-demo` (features `x`, `y`) and the pointer member `fs-demo` written from `expected`, plus the data folder of the tool.
pub fn tree() -> Tree {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("src");
    let data = dir.path().join("data");
    for d in ["crates/new/src", "crates/pointers/fs-demo/src", ".cargo"] {
        fs::create_dir_all(root.join(d)).unwrap();
    }
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("rename-stage2-map.toml"), MAP).unwrap();
    fs::write(data.join("retired-crate-names.tsv"), RETIRED).unwrap();
    fs::write(
        root.join(".cargo/config.toml"),
        "[registries.freesynergy]\nindex = \"file:///nonexistent-index\"\n",
    )
    .unwrap();
    fs::write(root.join("Cargo.toml"), "[workspace]\nresolver = \"2\"\nmembers = [\"crates/new\", \"crates/pointers/*\"]\n\n[workspace.package]\nversion = \"0.1.11\"\n").unwrap();
    fs::write(root.join("crates/new/Cargo.toml"), "[package]\nname = \"fs-kernel-demo\"\nversion.workspace = true\nedition = \"2021\"\n[features]\ndefault = []\ny = []\nx = []\n").unwrap();
    fs::write(root.join("crates/new/src/lib.rs"), "").unwrap();
    let rules = PointerRules::load(&data).unwrap();
    let pair = rules.map.pairs.iter().find(|p| p.old == "fs-demo").unwrap();
    let feats = vec!["x".to_string(), "y".to_string()];
    for (rel, text) in expected(pair, &rules.map.data, "0.1.11", "crates/new", &feats) {
        fs::write(root.join("crates/pointers/fs-demo").join(rel), text).unwrap();
    }
    Tree { dir, rules }
}

pub struct Case<'a> {
    pub line: &'a str,
    pub package: &'a str,
    pub api: &'a Api,
    pub with_data: bool,
    pub summary: Option<&'a Path>,
}

impl<'a> Case<'a> {
    pub fn new(api: &'a Api) -> Self {
        Self {
            line: LINE,
            package: "fs-demo",
            api,
            with_data: true,
            summary: None,
        }
    }
}

pub fn parse(line: &str) -> Vec<PackageSkip> {
    let text = format!("owner/demo 0.1.0 fs-demo fs-kernel-demo fs-away fs-unpublished\n{line}");
    parse_allow_file(&text).unwrap().package_skips
}

/// The gate with the package skip line; the tool `cargo-semver-checks` given is a file that does not exist: it must never be called.
pub fn go(t: &Tree, c: &Case) -> anyhow::Result<Outcome> {
    let skips = parse(c.line);
    let run = SkipRun {
        skips: &[],
        package_skips: &skips,
        pointers: c.with_data.then_some(&t.rules),
        api: c.api,
        repo: "owner/demo",
        tag: "v0.0.8",
        commit: "abc",
        summary: c.summary,
    };
    gate_skipping(
        &SemverArgs {
            registry: t
                .dir
                .path()
                .join("no-registry")
                .to_string_lossy()
                .into_owned(),
            package: c.package.into(),
            source: t.root(),
            version: None,
            semver_checks: Some(t.dir.path().join("never-called")),
            work_dir: t.dir.path().join("work"),
            strictly_lower: false,
            require_baseline: false,
        },
        &[],
        Some(&run),
    )
}

pub fn green() -> Api {
    api("success")
}
