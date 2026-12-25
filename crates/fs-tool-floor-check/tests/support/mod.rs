//! Shared fixtures of the floor gate tests: trees are written below `CARGO_TARGET_TMPDIR` (never `/tmp`).

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use fs_tool_floor_check::check;

pub const FLOOR: &str = r#"changed_by = "test rows"
[[floor]]
crate = "fs-kernel-interfaces"
first_good = "0.10.3"
reason = "the flaw"
advisory = "fix 0.10.3"
"#;

pub const NONE: [&str; 0] = [];

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub fn scratch(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{n}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn lock_with(versions: &[(&str, &str)]) -> String {
    versions
        .iter()
        .map(|(n, v)| format!("[[package]]\nname = \"{n}\"\nversion = \"{v}\"\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn tree(lock: Option<&str>, manifest: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = scratch("tree");
    if let Some(l) = lock {
        fs::write(dir.join("Cargo.lock"), l).unwrap();
    }
    if let Some(m) = manifest {
        fs::write(dir.join("Cargo.toml"), m).unwrap();
    }
    let data = dir.join("floor.toml");
    fs::write(&data, FLOOR).unwrap();
    (dir, data)
}

pub fn findings(lock: Option<&str>, manifest: Option<&str>) -> Vec<String> {
    let (dir, data) = tree(lock, manifest);
    check(&dir, &data, None).unwrap().findings
}

pub fn dep_manifest(section: &str, spec: &str) -> String {
    format!("[package]\nname = \"x\"\nversion = \"0.1.0\"\n\n[{section}]\n{spec}\n")
}
