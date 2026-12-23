//! Pattern: Specification (the scan: every file of the checkout is put to the predicate of `fs-program-rule`, forbidden ones are listed, the source among them is counted with its lines; the rest is data or only a hint).

use std::fs;
use std::path::Path;

use fs_program_rule::{forbidden, forbidden_by_bytes, Forbidden};

use super::kinds::Kinds;
use super::model::Counts;

/// Bytes of a file head that are read for the content check.
const HEAD: usize = 4096;

/// All files below `dir` (never the root `.git`; a `target` folder is NOT skipped: a CI checkout has none, and a committed one hides nothing), links are not followed but their name counts.
/// What cannot be read is named in `unreadable`, never skipped silently. A file is code when the rule says so by path, by content, by magic bytes, by its execute bit or as a toml with a Cargo table;
/// a file that is none of that and not a known kind of data goes to `unknown` (a hint only).
#[must_use]
pub fn scan(dir: &Path, kinds: &Kinds) -> Counts {
    let mut c = Counts::default();
    walk(dir, "", kinds, &mut c);
    c.forbidden.sort_by(|a, b| a.0.cmp(&b.0));
    c.unknown.sort();
    c.unreadable.sort();
    c
}

fn walk(root: &Path, rel: &str, kinds: &Kinds, c: &mut Counts) {
    let at = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    let rd = match fs::read_dir(&at) {
        Ok(rd) => rd,
        Err(e) => {
            c.unreadable
                .push(format!("{} ({e})", if rel.is_empty() { "." } else { rel }));
            return;
        }
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let path = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let Ok(meta) = fs::symlink_metadata(e.path()) else {
            c.unreadable.push(path);
            continue;
        };
        if meta.is_dir() {
            if !(rel.is_empty() && name == ".git") {
                walk(root, &path, kinds, c);
            }
            continue;
        }
        let bytes = if meta.is_file() {
            match fs::read(e.path()) {
                Ok(b) => Some(b),
                Err(err) => {
                    c.unreadable.push(format!("{path} ({err})"));
                    None
                }
            }
        } else {
            None
        };
        let text = bytes
            .as_deref()
            .map(|b| String::from_utf8_lossy(b).into_owned());
        let head = text.as_deref().map(|t| &t[..floor(t, HEAD)]);
        let why = forbidden(&path, head)
            .or_else(|| bytes.as_deref().and_then(forbidden_by_bytes))
            .or_else(|| is_executable(&meta).then_some(Forbidden::Executable))
            .or_else(|| {
                (path.to_ascii_lowercase().ends_with(".toml")
                    && text.as_deref().is_some_and(has_cargo_table))
                .then_some(Forbidden::CargoTable)
            });
        if let Some(why) = why {
            if kinds.is_uncounted(&path, text.as_deref()) {
                c.uncounted += 1;
            } else {
                c.lines += text.as_deref().map_or(0, |t| t.lines().count() as u64);
            }
            c.forbidden.push((path, why));
        } else if !kinds.is_known(&path) {
            c.unknown.push(path);
        }
    }
}

/// A toml with `[package]` or `[workspace]` at the top level.
fn has_cargo_table(text: &str) -> bool {
    toml::from_str::<toml::Table>(text)
        .is_ok_and(|t| t.contains_key("package") || t.contains_key("workspace"))
}

#[cfg(unix)]
fn is_executable(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.is_file() && meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_meta: &fs::Metadata) -> bool {
    false
}

/// The largest index `<= max` that is a char boundary.
fn floor(t: &str, max: usize) -> usize {
    let mut i = max.min(t.len());
    while !t.is_char_boundary(i) {
        i -= 1;
    }
    i
}
