//! Pattern: Specification (a folder is frozen when `locks/<name>.sha256` names it and the hash still matches; same value as the rule it replaces).

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for b in Sha256::digest(bytes) {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn collect(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) -> Option<()> {
    for entry in fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let kind = entry.file_type().ok()?;
        let path = entry.path();
        if kind.is_dir() {
            collect(base, &path, out)?;
        } else if kind.is_file() {
            let name = path.strip_prefix(base).ok()?.to_string_lossy().into_owned();
            out.push((name, hex(&fs::read(&path).ok()?)));
        }
    }
    Some(())
}

/// The hash of a folder: `<relpath>\0<sha256 of content>\n` per regular file, sorted by path bytes.
pub(crate) fn folder_hash(dir: &Path) -> Option<String> {
    let mut rows = Vec::new();
    collect(dir, dir, &mut rows)?;
    rows.sort();
    let mut text = String::new();
    for (n, h) in &rows {
        let _ = writeln!(text, "{n}\0{h}");
    }
    Some(hex(text.as_bytes()))
}

fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .find_map(|l| l.strip_prefix(key))
        .map(str::trim)
}

fn frozen_by(root: &Path, lock: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(lock).ok()?;
    let relative = field(&text, "ordner:")?.trim_end_matches('/');
    let named = Path::new(relative).file_name()? == lock.file_stem()?;
    let dir = root.join(relative).canonicalize().ok()?;
    let kept = dir.starts_with(root) && folder_hash(&dir)? == field(&text, "sha256:")?;
    (named && kept).then_some(dir)
}

/// The frozen folders of a checkout.
pub(crate) fn folders(root: &Path) -> Vec<PathBuf> {
    let Ok(locks) = fs::read_dir(root.join("locks")) else {
        return Vec::new();
    };
    locks
        .flatten()
        .map(|l| l.path())
        .filter(|l| l.extension().is_some_and(|e| e == "sha256"))
        .filter_map(|l| frozen_by(root, &l))
        .collect()
}
