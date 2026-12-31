//! Pattern: Specification (the folder `withdrawn/` of the tool repo: one record per withdrawn tool release, the file name is the version).
//!
//! A tagged release `vX.Y.Z` is withdrawn exactly when `withdrawn/X.Y.Z.toml` exists on main; the callers only ask for the existence of the file, this
//! reader is the check of the tool CI: the shape of every record, the name of the file, and no other file in the folder but its README.
//! Fail closed: an unreadable folder or record is an error, never "nothing withdrawn".

use std::fs;
use std::path::Path;

use serde::Deserialize;

/// The format word of a record.
pub const FORMAT: &str = "fs-tool-withdrawn/1";

/// The one file of the folder that is no record.
const README: &str = "README.md";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    version: String,
    reason: String,
}

/// Whether `text` is a release version `X.Y.Z` (three numbers, no leading zero, no pre-release: tags are `vX.Y.Z` only).
fn is_release_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
}

/// Checks one record: `file` is the file name (`X.Y.Z.toml`), `text` its content. Returns the version.
///
/// # Errors
/// The name is no version, the text is no record of the format, the version differs from the name, or the reason is empty, long or has several lines.
pub fn check_record(file: &str, text: &str) -> Result<String, String> {
    let version = file
        .strip_suffix(".toml")
        .filter(|v| is_release_version(v))
        .ok_or_else(|| format!("{file}: the name must be <X.Y.Z>.toml"))?;
    let record: Record = toml::from_str(text).map_err(|e| format!("{file}: {e}"))?;
    if record.format != FORMAT {
        return Err(format!("{file}: format must be {FORMAT:?}"));
    }
    if record.version != version {
        return Err(format!("{file}: version must equal the file name"));
    }
    let reason = record.reason.trim();
    if reason.is_empty() || reason.len() > 300 || reason.contains('\n') {
        return Err(format!(
            "{file}: reason must be one sentence (1 to 300 characters, one line)"
        ));
    }
    Ok(record.version)
}

/// Reads the folder: every record checked, the versions sorted; the README is the only other file.
///
/// # Errors
/// The folder or a file cannot be read, or any record or file name is wrong.
pub fn read_dir(dir: &Path) -> Result<Vec<String>, String> {
    let mut versions = Vec::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == README {
            continue;
        }
        // A record is a plain file: a link (or a folder) is refused, never followed.
        let kind = fs::symlink_metadata(entry.path()).map_err(|e| format!("{name}: {e}"))?;
        if !kind.file_type().is_file() {
            return Err(format!(
                "{name}: not a plain file (a link or a folder is refused)"
            ));
        }
        let text = fs::read_to_string(entry.path()).map_err(|e| format!("{name}: {e}"))?;
        versions.push(check_record(&name, &text)?);
    }
    versions.sort();
    Ok(versions)
}

/// Whether `version` (`X.Y.Z`) is withdrawn in `dir`.
///
/// # Errors
/// As [`read_dir`].
pub fn is_withdrawn(dir: &Path, version: &str) -> Result<bool, String> {
    Ok(read_dir(dir)?.iter().any(|v| v == version))
}

/// The folder only grows: `name_status` is the output of `git diff --name-status --no-renames <base> <head> -- withdrawn/`. A new record (`A`) is fine, so is a change of the
/// README; a removed, changed or renamed record is not (a withdrawal is never taken back: a fixed tool is a new tag).
///
/// # Errors
/// The first line that removes or changes a record, or a line that cannot be read.
pub fn append_only(name_status: &str) -> Result<(), String> {
    for line in name_status.lines().filter(|l| !l.trim().is_empty()) {
        let (status, path) = line
            .split_once('\t')
            .ok_or_else(|| format!("unreadable diff line: {line:?}"))?;
        let file = path.strip_prefix("withdrawn/").unwrap_or(path);
        let readme = file == README;
        let new_record = status == "A" && Path::new(file).extension().is_some_and(|e| e == "toml");
        if !(new_record || readme && matches!(status, "A" | "M")) {
            return Err(format!(
                "withdrawn/ only grows: {line:?} removes or changes a record"
            ));
        }
    }
    Ok(())
}
