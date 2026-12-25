//! Reading `Cargo.lock` and every `Cargo.toml` of a tree against the floor rows.
//!
//! Pattern: Pipes and Filters (walk -> parse -> compare each version with each row).

use std::fs;
use std::path::{Path, PathBuf};

use semver::{Comparator, Op, Version, VersionReq};
use toml::{Table, Value};

use crate::floor::Row;

/// The lowest version a requirement admits: the highest of the lower bounds of its comparators (`<` and `<=` give none, so 0.0.0).
///
/// Limit, stated: `>x.y.z` is judged by `x.y.z` itself (the true lowest is the next version), so it can only give a false red, never a false green.
#[must_use]
pub fn lowest(req: &VersionReq) -> Version {
    req.comparators
        .iter()
        .map(lower_bound)
        .max()
        .unwrap_or_else(|| Version::new(0, 0, 0))
}

fn lower_bound(c: &Comparator) -> Version {
    match c.op {
        Op::Less | Op::LessEq => Version::new(0, 0, 0),
        Op::Wildcard if c.minor.is_none() => Version::new(c.major, 0, 0),
        _ => Version {
            major: c.major,
            minor: c.minor.unwrap_or(0),
            patch: c.patch.unwrap_or(0),
            pre: c.pre.clone(),
            build: semver::BuildMetadata::EMPTY,
        },
    }
}

fn finding(file: &str, row: &Row, found: &Version) -> String {
    format!(
        "floor: {file}: {} {found} is below {} ({})",
        row.krate, row.first_good, row.advisory
    )
}

/// Findings of one `Cargo.lock` text.
///
/// # Errors
/// The lock is not TOML or a version in it is not semver (not run).
pub fn lock(file: &str, source: &str, rows: &[Row]) -> Result<Vec<String>, String> {
    let table: Table = source
        .parse()
        .map_err(|e| format!("{file}: not valid TOML: {e}"))?;
    let mut out = Vec::new();
    let Some(Value::Array(packages)) = table.get("package") else {
        return Ok(out);
    };
    for package in packages.iter().filter_map(Value::as_table) {
        let (Some(name), Some(version)) = (
            package.get("name").and_then(Value::as_str),
            package.get("version").and_then(Value::as_str),
        ) else {
            continue;
        };
        for row in rows.iter().filter(|r| r.krate == name) {
            let found = Version::parse(version).map_err(|e| {
                format!("{file}: the version \"{version}\" of {name} is not semver: {e}")
            })?;
            if found < row.first_good {
                out.push(finding(file, row, &found));
            }
        }
    }
    Ok(out)
}

const KINDS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

fn kinds_of<'a>(parent: &'a Table, found: &mut Vec<&'a Table>) {
    for kind in KINDS {
        if let Some(Value::Table(t)) = parent.get(kind) {
            found.push(t);
        }
    }
}

fn dependency_tables(manifest: &Table) -> Vec<&Table> {
    let mut found = Vec::new();
    kinds_of(manifest, &mut found);
    if let Some(Value::Table(t)) = manifest
        .get("workspace")
        .and_then(Value::as_table)
        .and_then(|ws| ws.get("dependencies"))
    {
        found.push(t);
    }
    if let Some(Value::Table(targets)) = manifest.get("target") {
        for target in targets.values().filter_map(Value::as_table) {
            kinds_of(target, &mut found);
        }
    }
    found
}

/// Findings of one `Cargo.toml` text.
///
/// # Errors
/// The manifest is not TOML or a version requirement of a floor crate is not valid (not run).
pub fn manifest(file: &str, source: &str, rows: &[Row]) -> Result<Vec<String>, String> {
    let table: Table = source
        .parse()
        .map_err(|e| format!("{file}: not valid TOML: {e}"))?;
    let mut out = Vec::new();
    for deps in dependency_tables(&table) {
        for (key, spec) in deps {
            let (name, requirement) = match spec {
                Value::String(req) => (key.as_str(), Some(req.as_str())),
                Value::Table(t) => (
                    t.get("package").and_then(Value::as_str).unwrap_or(key),
                    t.get("version").and_then(Value::as_str),
                ),
                _ => continue,
            };
            let Some(requirement) = requirement else {
                continue;
            };
            for row in rows.iter().filter(|r| r.krate == name) {
                let req = VersionReq::parse(requirement).map_err(|e| {
                    format!("{file}: the requirement \"{requirement}\" of {name} is not valid: {e}")
                })?;
                let low = lowest(&req);
                if low < row.first_good {
                    out.push(finding(file, row, &low));
                }
            }
        }
    }
    Ok(out)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        let kind = entry
            .file_type()
            .map_err(|e| format!("cannot read {}: {e}", entry.path().display()))?;
        let name = entry.file_name();
        if kind.is_dir() {
            if name != "target" && name != ".git" {
                walk(&entry.path(), out)?;
            }
        } else if kind.is_file() && name == "Cargo.toml" {
            out.push(entry.path());
        }
    }
    Ok(())
}

/// Every finding of a repo tree: the lock at the root (if present), then every `Cargo.toml` in path order.
///
/// # Errors
/// An unreadable or unparseable input (not run).
pub fn tree(root: &Path, rows: &[Row]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let lock_path = root.join("Cargo.lock");
    if lock_path.is_file() {
        let text = fs::read_to_string(&lock_path)
            .map_err(|e| format!("cannot read {}: {e}", lock_path.display()))?;
        out.extend(lock("Cargo.lock", &text, rows)?);
    }
    let mut manifests = Vec::new();
    walk(root, &mut manifests)?;
    manifests.sort();
    for path in manifests {
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let shown = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string();
        out.extend(manifest(&shown, &text, rows)?);
    }
    Ok(out)
}
