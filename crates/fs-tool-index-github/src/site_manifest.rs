//! Pattern: none (the list of hashes that goes with a generated site: `MANIFEST.sha256`, lines `<64 hex>  <path>`, sorted by path).
//!
//! The deploy step takes the site as an artifact and checks it against this list before it publishes anything: a file that is missing, changed or
//! not listed is RED. The list never names itself.
//!
//! WHAT IT PROVES AND WHAT NOT: the list is unsigned and lies next to the files it covers. It proves that what is deployed equals what was
//! generated (drift, truncation, a stray file), not that the site is ours. Authenticity comes from the attested `.crate` files the generator takes
//! (attestation check, R4 nightly compare), never from this list.

use std::collections::BTreeMap;
use std::path::Path;

use fs_tool_index_generator::sha256_hex;

/// The name of the list, in the root of the site.
pub const MANIFEST_NAME: &str = "MANIFEST.sha256";

/// The list for `files` (path to text), one line per file, sorted by path, each line ending in a newline.
#[must_use]
pub fn manifest_text(files: &BTreeMap<String, String>) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    for (path, text) in files.iter().filter(|(p, _)| p.as_str() != MANIFEST_NAME) {
        let _ = writeln!(out, "{}  {path}", sha256_hex(text.as_bytes()));
    }
    out
}

/// A path the list may name: relative, no `..`, no empty part, no backslash.
fn path_ok(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && path
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != "..")
}

fn parse_line(line: &str) -> Result<(&str, &str), String> {
    let (hash, path) = line
        .split_once("  ")
        .ok_or_else(|| format!("bad manifest line `{line}`"))?;
    let hex = hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !hex || !path_ok(path) || path == MANIFEST_NAME {
        return Err(format!("bad manifest line `{line}`"));
    }
    Ok((hash, path))
}

/// Reads one file of the site after a fresh check that it is a regular file and no link (a link swapped in after the walk is refused).
fn read_regular(path: &Path) -> Result<Vec<u8>, String> {
    let kind = std::fs::symlink_metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .file_type();
    if !kind.is_file() {
        return Err(format!(
            "not a regular file (or a link): {}",
            path.display()
        ));
    }
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn files_below(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let kind = std::fs::symlink_metadata(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .file_type();
        if kind.is_symlink() {
            return Err(format!("a link in the site: {}", path.display()));
        }
        if kind.is_dir() {
            files_below(base, &path, out)?;
        } else if !kind.is_file() {
            // a pipe or a socket would make the read block the deploy
            return Err(format!(
                "not a regular file in the site: {}",
                path.display()
            ));
        } else {
            let rel = path.strip_prefix(base).map_err(|e| e.to_string())?;
            // the list always uses `/`, on every system
            let parts: Vec<_> = rel.iter().map(|p| p.to_string_lossy()).collect();
            out.push(parts.join("/"));
        }
    }
    Ok(())
}

/// Checks the site in `dir` against its `MANIFEST.sha256`: every listed file is there with the listed hash, no file is unlisted, no path is listed
/// twice, the list is sorted. Returns the number of files.
///
/// # Errors
/// The first difference, as text.
pub fn verify_manifest(dir: &Path) -> Result<usize, String> {
    // the walk comes FIRST: a link anywhere in the site is refused before any listed file is read
    let mut found = Vec::new();
    files_below(dir, dir, &mut found)?;
    found.retain(|f| f != MANIFEST_NAME);
    found.sort();
    let list = std::fs::read_to_string(dir.join(MANIFEST_NAME))
        .map_err(|e| format!("{MANIFEST_NAME}: {e}"))?;
    let mut listed: Vec<&str> = Vec::new();
    for line in list.lines() {
        let (hash, path) = parse_line(line)?;
        if listed.last().is_some_and(|last| *last >= path) {
            return Err(format!("`{path}` is listed twice or out of order"));
        }
        let bytes = read_regular(&dir.join(path))?;
        if sha256_hex(&bytes) != hash {
            return Err(format!("`{path}` differs from the listed hash"));
        }
        listed.push(path);
    }
    if listed.is_empty() {
        return Err(
            "the site is empty: an empty list never verifies (it would wipe the published index)"
                .to_string(),
        );
    }
    if let Some(extra) = found.iter().find(|f| !listed.contains(&f.as_str())) {
        return Err(format!("`{extra}` is in the site but not in the list"));
    }
    Ok(listed.len())
}

/// Writes `MANIFEST.sha256` over EVERY file below `dir` (binary files such as the `.crate` files included), the one writer of the list for a whole
/// site root. Returns the number of files listed.
///
/// # Errors
/// A link below `dir`, a file that cannot be read, an empty site (nothing to list), or the list cannot be written.
pub fn write_manifest(dir: &Path) -> Result<usize, String> {
    use std::fmt::Write as _;
    let mut found = Vec::new();
    files_below(dir, dir, &mut found)?;
    found.retain(|f| f != MANIFEST_NAME);
    found.sort();
    if found.is_empty() {
        return Err("the site is empty: there is nothing to list".to_string());
    }
    let mut list = String::new();
    for path in &found {
        if !path_ok(path) {
            return Err(format!("`{path}` cannot be listed"));
        }
        let bytes = read_regular(&dir.join(path))?;
        let _ = writeln!(list, "{}  {path}", sha256_hex(&bytes));
    }
    std::fs::write(dir.join(MANIFEST_NAME), list).map_err(|e| format!("{MANIFEST_NAME}: {e}"))?;
    Ok(found.len())
}
