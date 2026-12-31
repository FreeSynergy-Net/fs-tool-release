//! Pattern: Facade over a small pure core (`parse_record`, `discover`, `view`): every repo carries its own record `.fs/repo.toml` (name, display name); `repo-links`
//! DISCOVERS the records by scanning the checkout roots (never a master list, never a path written down) and makes a read-only view for people, a folder of
//! symlinks. `patch-local` asks the same scan (see [`linked_paths`]) so a crate of a named repo is taken from the checkout that names it.
//! Rules (A1 row 15219): a record key may only ADD a check (this record has no such key yet: only `name` and `display`, unknown keys are refused); a missing or
//! unparsable record is a finding with the repo folder, never a silent skip; discovery reads only below the roots and follows no link.

use clap::{Args, Subcommand};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The roots as data (`data/patch-local-roots.toml`), the same list `patch-local` looks in.
const ROOTS: &str = include_str!("../../../data/patch-local-roots.toml");
/// The marker file of a view folder: it says "links only, never commit here" and tells this command the folder is its own.
pub const MARKER: &str = ".fs-repo-links";
/// The record of a repo, relative to its folder.
pub const RECORD: &str = ".fs/repo.toml";

/// Arguments of `repo-links`.
#[derive(Args)]
pub struct RepoLinksArgs {
    #[command(subcommand)]
    pub what: What,
}

/// What `repo-links` does.
#[derive(Subcommand)]
pub enum What {
    /// Scan the roots for `.fs/repo.toml`, print every repo found and every finding; read only.
    Check,
    /// Write the view: a symlink `<display>` to the checkout of every repo found into FOLDER (empty or made by this command; never inside a git work tree).
    View {
        /// The view folder (created when missing).
        folder: PathBuf,
    },
}

/// The record of one repo: closed keys.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// The GitHub repo name.
    pub name: String,
    /// What people call it (hand kept, full words).
    pub display: String,
}

#[derive(Deserialize)]
struct RootsFile {
    roots: Vec<PathBuf>,
    depth: usize,
}

/// A repo name or display name is `[a-z0-9-]{1,64}`.
fn plain(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Parses one record: closed keys, plain names, a display that does not look like a repo name (`fs-` prefix).
///
/// # Errors
/// The fault, as text.
pub fn parse_record(text: &str) -> Result<Record, String> {
    let r: Record = toml::from_str(text).map_err(|e| format!("does not parse: {e}"))?;
    if !plain(&r.name) {
        return Err(format!("name {:?} is not [a-z0-9-]{{1,64}}", r.name));
    }
    if !plain(&r.display) || r.display.starts_with("fs-") {
        return Err(format!(
            "display {:?} is not [a-z0-9-]{{1,64}} or starts with fs-",
            r.display
        ));
    }
    Ok(r)
}

/// One repo found on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its record.
    pub record: Record,
    /// Its folder (a real folder, no link followed).
    pub path: PathBuf,
}

/// What a scan found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Scan {
    /// The repos with a good record whose name and display stand once.
    pub repos: Vec<Found>,
    /// Faults, each with its folder: unparsable records, a name or display that stands twice (nothing is guessed: those repos are NOT in `repos`).
    pub findings: Vec<String>,
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, Result<Record, String>)>) {
    let record = dir.join(RECORD);
    if fs::symlink_metadata(&record).is_ok_and(|m| m.is_file()) {
        let parsed = fs::read_to_string(&record)
            .map_err(|e| format!("cannot be read: {e}"))
            .and_then(|t| parse_record(&t));
        out.push((dir.to_path_buf(), parsed));
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()))
        .filter(|e| {
            let n = e.file_name();
            let n = n.to_string_lossy();
            n != "target" && !n.starts_with('.')
        })
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for d in dirs {
        walk(&d, depth - 1, out);
    }
}

/// Scans `roots` down to `depth` levels. A repo whose name stands in two checkouts, or whose display is used by another name, is a finding (and not linked).
#[must_use]
pub fn discover(roots: &[PathBuf], depth: usize) -> Scan {
    let mut raw = Vec::new();
    for r in roots {
        walk(r, depth, &mut raw);
    }
    let mut scan = Scan::default();
    let mut good = Vec::new();
    for (path, parsed) in raw {
        match parsed {
            Ok(record) => good.push(Found { record, path }),
            Err(why) => scan
                .findings
                .push(format!("{}: record {why}", path.display())),
        }
    }
    let mut by_name: BTreeMap<&str, Vec<&Found>> = BTreeMap::new();
    let mut display_of: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for f in &good {
        by_name.entry(&f.record.name).or_default().push(f);
        display_of
            .entry(&f.record.display)
            .or_default()
            .insert(&f.record.name);
    }
    let names: BTreeSet<&str> = by_name.keys().copied().collect();
    for f in &good {
        let twice = by_name[f.record.name.as_str()].len() > 1;
        let shared = display_of[f.record.display.as_str()].len() > 1;
        let is_a_name = names.contains(f.record.display.as_str());
        if twice {
            scan.findings.push(format!(
                "{}: the name {} stands in more than one checkout",
                f.path.display(),
                f.record.name
            ));
        } else if shared {
            scan.findings.push(format!(
                "{}: the display {} is used by another repo",
                f.path.display(),
                f.record.display
            ));
        } else if is_a_name {
            scan.findings.push(format!(
                "{}: the display {} equals the name of a repo",
                f.path.display(),
                f.record.display
            ));
        } else {
            scan.repos.push(f.clone());
        }
    }
    scan
}

/// The scan with the roots and depth of the data file, for `patch-local` and the commands.
///
/// # Errors
/// The roots data does not parse.
pub fn shipped_scan() -> Result<Scan, String> {
    let d: RootsFile =
        toml::from_str(ROOTS).map_err(|e| format!("the roots data does not parse: {e}"))?;
    Ok(discover(&d.roots, d.depth))
}

/// The checkouts the records name, by GitHub repo name (what `patch-local` takes first).
#[must_use]
pub fn linked_paths(scan: &Scan) -> BTreeMap<String, PathBuf> {
    scan.repos
        .iter()
        .map(|f| (f.record.name.clone(), f.path.clone()))
        .collect()
}
