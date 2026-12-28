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

/// What a count run found: the locks seen with their old-line counts, and every place it could not look (never silently skipped).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counted {
    /// `(path relative to dir, lines naming the old index)`, sorted by path; a lock with no old line is listed with 0.
    pub locks: Vec<(PathBuf, usize)>,
    /// `path: reason` of every folder, lock or symlinked lock that could not be read, and of a `dir` that is missing; a total with an entry here, or with
    /// no lock seen at all, is no proof of 0.
    pub unreadable: Vec<String>,
}

fn walk_counting(dir: &Path, root: &Path, old: &str, out: &mut Counted) {
    let rd = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            out.unreadable.push(format!("{}: {e}", dir.display()));
            return;
        }
    };
    for entry in rd {
        let e = match entry {
            Ok(e) => e,
            Err(err) => {
                out.unreadable.push(format!(
                    "{}: an entry could not be read: {err}",
                    dir.display()
                ));
                continue;
            }
        };
        let p = e.path();
        let Ok(kind) = e.file_type() else {
            out.unreadable
                .push(format!("{}: file type unreadable", p.display()));
            continue;
        };
        let name = e.file_name().to_string_lossy().to_string();
        if kind.is_symlink() {
            if name == "Cargo.lock" {
                out.unreadable
                    .push(format!("{}: a symlinked lock is not followed", p.display()));
            }
            continue;
        }
        if kind.is_dir() {
            if name != "target" && name != ".git" {
                walk_counting(&p, root, old, out);
            }
        } else if name == "Cargo.lock" {
            let rel = p.strip_prefix(root).unwrap_or(&p).to_path_buf();
            match fs::read_to_string(&p) {
                Ok(text) => out.locks.push((
                    rel,
                    fs_tool_sys::registry_switch::count_old_lines(old, &text),
                )),
                Err(e) => out.unreadable.push(format!("{}: {e}", p.display())),
            }
        }
    }
}

/// The old-address count of every `Cargo.lock` below `dir` (R5 count mode, read only), from the old address alone; the counted spellings are those of
/// [`fs_tool_sys::registry_switch::count_old_lines`]. A missing or unreadable `dir`, an unreadable folder or lock and a symlinked lock are listed in
/// `unreadable`, never skipped.
#[must_use]
pub fn count_dir(dir: &Path, old: &str) -> Counted {
    let mut out = Counted::default();
    if !dir.is_dir() {
        out.unreadable
            .push(format!("{}: not a readable folder", dir.display()));
        return out;
    }
    walk_counting(dir, dir, old, &mut out);
    out.locks.sort();
    out
}
