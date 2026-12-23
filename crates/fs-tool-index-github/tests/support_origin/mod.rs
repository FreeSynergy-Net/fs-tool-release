//! Shared fixtures: a real git origin with the data files, a clone of it as the tool checkout, and a reader that trusts that origin.

#![allow(dead_code)] // each test file uses a part
use std::path::{Path, PathBuf};
use std::process::Command;

use fs_tool_index_github::OriginReader;

pub const GIT: &str = "/usr/bin/git";
pub const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
pub const COMMIT: &str = "eab685cd24414fc1c390af941019cb4df5279b08";

pub fn git(dir: &Path, args: &[&str]) {
    let out = Command::new(GIT)
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "-c",
            "init.defaultBranch=main",
        ])
        .args(args)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

pub fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    dir
}

/// An origin repo with the five data files committed on main, and a clone of it that is the tool checkout.
pub fn origin_and_clone(name: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let root = scratch(name);
    let (origin, clone) = (root.join("origin"), root.join("clone"));
    std::fs::create_dir_all(origin.join("data")).expect("mkdir");
    git(&origin, &["init", "-q"]);
    for (file, text) in files {
        std::fs::write(origin.join("data").join(file), text).expect("write");
    }
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "-m", "data"]);
    let out = Command::new(GIT)
        .args(["clone", "-q"])
        .arg(&origin)
        .arg(&clone)
        .output()
        .expect("clone");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (origin, clone)
}

/// The tool checkout trusts the test origin (a folder) only through the test-double feature.
pub fn reader(origin: &Path, clone: &Path) -> OriginReader {
    OriginReader::production(&[GIT], clone)
        .expect("git")
        .allowing_origin(origin.to_str().expect("utf-8 path"))
}
