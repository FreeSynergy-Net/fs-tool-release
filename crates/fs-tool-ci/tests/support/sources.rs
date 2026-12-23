//! Test support for the source gates: a checkout in a temp folder from a list of files, lock and manifest texts.

use std::fmt::Write as _;
use std::fs;

use fs_tool_ci::sources::{check, Finding, Gate, Kind, Own};
use tempfile::TempDir;

pub const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
pub const SUM: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// A checkout with these files (path, text); folders are made.
pub fn tree(files: &[(&str, &str)]) -> TempDir {
    let d = tempfile::tempdir().unwrap();
    for (p, t) in files {
        let f = d.path().join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, t).unwrap();
    }
    d
}

/// The findings of one gate in a checkout.
pub fn of(files: &[(&str, &str)], kind: Kind, gate: Gate) -> Vec<Finding> {
    of_own(files, kind, gate, &own())
}

/// The findings of one gate with a given list of own crates.
pub fn of_own(files: &[(&str, &str)], kind: Kind, gate: Gate, own: &Own) -> Vec<Finding> {
    let d = tree(files);
    check(d.path(), kind, own)
        .into_iter()
        .filter(|f| f.gate == gate)
        .collect()
}

/// The own crates of the tests: an allow list as the registry repo writes it.
pub fn own() -> Own {
    Own::from_allow_list(ALLOW).unwrap()
}

pub const ALLOW: &str = "# test list\nFreeSynergy-Net/fs-types 0.0.7 fs-types fs-conformance fs-records\nFreeSynergy-Net/fs-objects 0.1.0 fs-objects\nFreeSynergy-Net/fs-interfaces 0.2.0 fs-interfaces fs-module\nFreeSynergy-Net/fs-capnpc 0.2.3 capnp-compiler # line may be active\n";

/// A lock text: the program `app` and these packages `(name, version, source)`.
pub fn lock(pkgs: &[(&str, &str, &str)]) -> String {
    let mut s = String::from("version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\n");
    for (n, v, src) in pkgs {
        write!(
            s,
            "\n[[package]]\nname = \"{n}\"\nversion = \"{v}\"\nsource = \"{src}\"\n"
        )
        .unwrap();
        if src.starts_with("registry+") {
            writeln!(s, "checksum = \"{SUM}\"").unwrap();
        }
    }
    s
}

pub const REG: &str = "registry+https://github.com/FreeSynergy-Net/fs-crates";
pub const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

pub fn git_src(repo: &str) -> String {
    format!("git+https://github.com/FreeSynergy-Net/{repo}?tag=v0.0.8#{SHA}")
}

/// A library manifest with a body below `[package]`.
pub fn manifest(body: &str) -> String {
    format!("[package]\nname = \"lib\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n{body}\n")
}
