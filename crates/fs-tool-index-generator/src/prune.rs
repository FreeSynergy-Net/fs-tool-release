//! Pattern: Specification (which versions of the generated index are worth keeping: the ones a live lock names and the newest of every compatible series).
//!
//! The rule (cut 2 of the size measurement, run 52336067185: 2024 files / 174 MB before, about 720 files / 68 MB after): keep a version when a `Cargo.lock` of a live repo names it, or when it is the highest
//! version of its SEMVER-COMPATIBLE series; drop the rest. A yanked row is never the top while a live one exists, and a pre-release never takes the place of the newest release (it stays in addition when it is newer). A series is what Cargo calls compatible: `x.y.z` with `x >= 1` is series `x`, `0.y.z`
//! with `y >= 1` is series `0.y`, `0.0.z` is series `0.0.z` (each its own: `^0.0.3` never matches `0.0.4`). A version that is no semver string
//! is never dropped. Pure and deterministic: the same report and the same locks give the same files, byte for byte.

use std::collections::{BTreeMap, BTreeSet};

use crate::generate::Report;
use crate::row::{file_text, path_of, Row};

/// The `(name, version)` pairs that the locks of the live repos name, and the ones held besides them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Locked {
    names: BTreeSet<(String, String)>,
    held: BTreeSet<(String, String)>,
}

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
                    self.names.insert((n.to_string(), v.to_string()));
                }
                _ => return Err("a package has no name or no version".into()),
            }
        }
        Ok(())
    }

    /// How many `(name, version)` pairs the locks name.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// No lock named anything (a run with no lock at all is refused by the caller, never read as "keep only the newest").
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Keeps a version that a lock does not name (a row the last deployed index served). A held version does not count for [`Locked::is_empty`]: a run
    /// with no lock at all stays refused.
    pub fn hold(&mut self, name: &str, version: &str) {
        self.held.insert((name.to_string(), version.to_string()));
    }

    fn names(&self, name: &str, version: &str) -> bool {
        let key = (name.to_string(), version.to_string());
        self.names.contains(&key) || self.held.contains(&key)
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

/// The versions that stay of one series: the newest NON-yanked release, the newest NON-yanked pre-release when it is newer than that release (a
/// `1.1.0-rc.1` above `1.0.0` must not take the place of `1.0.0`: `^1` would resolve to nothing), and, when every row of the series is yanked, the
/// newest row. Yanked rows are never a top while a non-yanked one exists.
fn tops<'a>(rows: &[&'a Row]) -> Vec<&'a str> {
    let parsed = |row: &&'a Row| semver::Version::parse(&row.vers).ok().map(|v| (v, *row));
    let all: Vec<(semver::Version, &Row)> = rows.iter().filter_map(parsed).collect();
    let live = |pre: bool| {
        all.iter()
            .filter(|(v, row)| !row.yanked && v.pre.is_empty() != pre)
            .max_by(|a, b| a.0.cmp(&b.0))
    };
    let (release, pre) = (live(false), live(true));
    let mut out: Vec<&str> = Vec::new();
    if let Some((_, row)) = release {
        out.push(&row.vers);
    }
    if let Some((v, row)) = pre {
        if release.is_none_or(|(r, _)| v > r) {
            out.push(&row.vers);
        }
    }
    if out.is_empty() {
        if let Some((_, row)) = all.iter().max_by(|a, b| a.0.cmp(&b.0)) {
            out.push(&row.vers);
        }
    }
    out
}

/// The newest version (by semver) among `rows`, as written in the row; `None` for no row or no semver version among them.
#[must_use]
pub fn newest(rows: &[Row]) -> Option<String> {
    rows.iter()
        .filter_map(|r| semver::Version::parse(&r.vers).ok().map(|v| (v, &r.vers)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, v)| v.clone())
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
        let mut by_series: BTreeMap<(u64, u64, u64), Vec<&Row>> = BTreeMap::new();
        for row in &list {
            if let Some(s) = series(&row.vers) {
                by_series.entry(s).or_default().push(row);
            }
        }
        let top: BTreeSet<&str> = by_series.values().flat_map(|rows| tops(rows)).collect();
        let kept: Vec<Row> = list
            .iter()
            .filter(|row| {
                let keep = series(&row.vers).is_none()
                    || locked.names(&name, &row.vers)
                    || top.contains(row.vers.as_str());
                if !keep {
                    dropped.push((name.clone(), row.vers.clone()));
                }
                keep
            })
            .cloned()
            .collect();
        out.files.insert(path_of(&name), file_text(&kept));
        for row in &kept {
            if let Some(class) = report.classes.get(&(name.clone(), row.vers.clone())) {
                out.classes
                    .insert((name.clone(), row.vers.clone()), class.clone());
            }
        }
        out.rows.insert(name, kept);
    }
    (out, dropped)
}
