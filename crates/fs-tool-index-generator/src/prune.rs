//! Pattern: Specification (which versions of the generated index are worth keeping: the ones a live lock names and the newest of every compatible series).
//!
//! The rule (C7's cut 2, measured on run 52336067185): keep a version when a `Cargo.lock` of a live repo names it, or when it is the highest
//! version of its SEMVER-COMPATIBLE series; drop the rest. A series is what Cargo calls compatible: `x.y.z` with `x >= 1` is series `x`, `0.y.z`
//! with `y >= 1` is series `0.y`, `0.0.z` is series `0.0.z` (each its own: `^0.0.3` never matches `0.0.4`). A version that is no semver string
//! is never dropped. Pure and deterministic: the same report and the same locks give the same files, byte for byte.

use std::collections::{BTreeMap, BTreeSet};

use crate::generate::Report;
use crate::import::version_order;
use crate::row::{file_text, path_of, Row};

/// The `(name, version)` pairs that the locks of the live repos name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locked(BTreeSet<(String, String)>);

impl Locked {
    /// Adds every `[[package]]` of one `Cargo.lock` text.
    ///
    /// # Errors
    /// The text is not TOML, or a package has no string name or version (a half-read lock must never shrink the keep set silently).
    pub fn add_lock(&mut self, text: &str) -> Result<(), String> {
        let doc: toml::Table = text.parse().map_err(|e| format!("not a lock file: {e}"))?;
        let Some(packages) = doc.get("package") else {
            return Ok(());
        };
        let packages = packages.as_array().ok_or("`package` is not a list")?;
        for package in packages {
            let name = package.get("name").and_then(toml::Value::as_str);
            let version = package.get("version").and_then(toml::Value::as_str);
            match (name, version) {
                (Some(n), Some(v)) => {
                    self.0.insert((n.to_string(), v.to_string()));
                }
                _ => return Err("a package has no name or no version".into()),
            }
        }
        Ok(())
    }

    /// How many `(name, version)` pairs the locks name.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// No lock named anything (a run with no lock at all is refused by the caller, never read as "keep only the newest").
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn names(&self, name: &str, version: &str) -> bool {
        self.0.contains(&(name.to_string(), version.to_string()))
    }
}

/// The series of a version: what Cargo treats as compatible. `None` for a string that is no semver version.
fn series(version: &str) -> Option<(u64, u64, u64)> {
    let v = semver::Version::parse(version).ok()?;
    Some(match (v.major, v.minor) {
        (0, 0) => (0, 0, v.patch),
        (0, minor) => (0, minor, 0),
        (major, _) => (major, 0, 0),
    })
}

/// The report without the droppable versions, and the dropped `(name, version)` pairs. `files` and `rows` are rebuilt for every crate that lost a row;
/// `red` and `first_seen` carry over unchanged.
#[must_use]
pub fn prune(report: Report, locked: &Locked) -> (Report, Vec<(String, String)>) {
    let mut out = Report {
        red: report.red,
        first_seen: report.first_seen,
        ..Report::default()
    };
    let mut dropped = Vec::new();
    for (name, list) in report.rows {
        let mut top: BTreeMap<(u64, u64, u64), &Row> = BTreeMap::new();
        for row in &list {
            if let Some(s) = series(&row.vers) {
                let better = top
                    .get(&s)
                    .is_none_or(|old| version_order(&row.vers, &old.vers).is_gt());
                if better {
                    top.insert(s, row);
                }
            }
        }
        let kept: Vec<Row> = list
            .iter()
            .filter(|row| {
                let keep = series(&row.vers).is_none()
                    || locked.names(&name, &row.vers)
                    || series(&row.vers)
                        .and_then(|s| top.get(&s))
                        .is_some_and(|t| t.vers == row.vers);
                if !keep {
                    dropped.push((name.clone(), row.vers.clone()));
                }
                keep
            })
            .cloned()
            .collect();
        out.files.insert(path_of(&name), file_text(&kept));
        out.rows.insert(name, kept);
    }
    (out, dropped)
}
