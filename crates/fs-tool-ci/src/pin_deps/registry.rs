//! Pattern: Command (the registry switch of one repo: the old crate repository URL becomes the new one in `.cargo/config.toml` and in the source
//! lines of `Cargo.lock`, and every other place that still names the old URL is listed; versions and checksums are never touched).

use std::fs;
use std::path::{Path, PathBuf};

pub use fs_tool_sys::registry_switch::Switch;

/// What one run found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Switched {
    /// Files whose text changes (or changed).
    pub changed: Vec<PathBuf>,
    /// Places that still name the old URL after the switch: `path:line` and the kind (`patch` for a `[patch."<old>"]` header).
    pub left: Vec<String>,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if name != "target" && name != ".git" {
                walk(&p, out);
            }
        } else {
            out.push(p);
        }
    }
}

/// Runs the switch over `dir`: writes the new text unless `check`, and lists what still names the old URL.
#[must_use]
pub fn switch_dir(dir: &Path, s: &Switch, check: bool) -> Switched {
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    let mut done = Switched::default();
    for f in files {
        let Ok(text) = fs::read_to_string(&f) else {
            continue;
        };
        let rel = f.strip_prefix(dir).unwrap_or(&f).to_path_buf();
        let name = f.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let in_cargo_dir = f
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|n| n == ".cargo");
        let new = match name {
            "config.toml" | "config" if in_cargo_dir => s.config_text(&text),
            "Cargo.lock" => s.lock_text(&text),
            _ => text.clone(),
        };
        if new != text {
            done.changed.push(rel.clone());
            if !check && fs::write(&f, &new).is_err() {
                done.left.push(format!("{}: cannot write", rel.display()));
                continue;
            }
        }
        for (i, line) in new.lines().enumerate() {
            if line.contains(&s.old) {
                let kind = if line.trim_start().starts_with("[patch.") {
                    "patch block"
                } else {
                    "old address"
                };
                done.left
                    .push(format!("{}:{}: {kind}", rel.display(), i + 1));
            }
        }
    }
    done
}

/// The old-address count of every `Cargo.lock` below `dir` (R5 count mode, read only): `(path relative to dir, lines naming the old index)`,
/// sorted by path; a lock with no old line is listed with 0, so the list is also the list of the locks seen.
#[must_use]
pub fn count_dir(dir: &Path, s: &Switch) -> Vec<(PathBuf, usize)> {
    let mut files = Vec::new();
    walk(dir, &mut files);
    files.sort();
    files
        .into_iter()
        .filter(|f| f.file_name().is_some_and(|n| n == "Cargo.lock"))
        .filter_map(|f| {
            let text = fs::read_to_string(&f).ok()?;
            let rel = f.strip_prefix(dir).unwrap_or(&f).to_path_buf();
            Some((rel, s.lock_count(&text)))
        })
        .collect()
}
