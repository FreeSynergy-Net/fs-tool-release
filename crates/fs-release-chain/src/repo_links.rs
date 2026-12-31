//! Pattern: Facade over a small pure core (`parse`, `resolve`, `view`): `repo-links` reads the ONE link table (`data/repo-links.toml`: repo name, display name,
//! optional path) and makes a read-only view for people, a folder of symlinks. `patch-local` reads the same table (see [`linked_paths`]) so a crate of a named repo is
//! taken from the named checkout. Nothing is copied, nothing is committed: the view folder is refused inside a git work tree and unless it is empty or carries the
//! marker of this view; only links this command made are ever removed.

use clap::{Args, Subcommand};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// The link table as data (`data/repo-links.toml`).
const TABLE: &str = include_str!("../../../data/repo-links.toml");
/// The roots as data (`data/patch-local-roots.toml`), the same list `patch-local` looks in.
const ROOTS: &str = include_str!("../../../data/patch-local-roots.toml");
/// The marker file of a view folder: it says "links only, never commit here" and tells this command the folder is its own.
pub const MARKER: &str = ".fs-repo-links";

/// Arguments of `repo-links`.
#[derive(Args)]
pub struct RepoLinksArgs {
    #[command(subcommand)]
    pub what: What,
}

/// What `repo-links` does.
#[derive(Subcommand)]
pub enum What {
    /// Check the table (display names, paths) and print where every repo is checked out on this machine; read only.
    Check,
    /// Write the view: a symlink `<display>` to the checkout of every repo of the table into FOLDER (empty or made by this command; never inside a git work tree).
    View {
        /// The view folder (created when missing).
        folder: PathBuf,
    },
}

/// One entry of the table.
#[derive(Debug, Deserialize, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The GitHub repo name.
    pub name: String,
    /// What people call it.
    pub display: String,
    /// Relative to a root; none = `<root>/<name>`.
    #[serde(default)]
    pub path: Option<PathBuf>,
}

#[derive(Deserialize)]
struct Table {
    repo: Vec<Entry>,
}

#[derive(Deserialize)]
struct RootsFile {
    roots: Vec<PathBuf>,
}

/// A repo name or display name is `[a-z0-9-]{1,64}`.
fn plain(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Parses and checks a table: names and display names plain and unique, no display equal to the name of any entry, a path relative without `..` and
/// without a control character. Every fault is listed.
///
/// # Errors
/// The list of faults.
pub fn parse(text: &str) -> Result<Vec<Entry>, Vec<String>> {
    let table: Table =
        toml::from_str(text).map_err(|e| vec![format!("the table does not parse: {e}")])?;
    let mut faults = Vec::new();
    let names: BTreeSet<&str> = table.repo.iter().map(|e| e.name.as_str()).collect();
    let mut seen_names = BTreeSet::new();
    let mut seen_display = BTreeSet::new();
    for e in &table.repo {
        if !plain(&e.name) {
            faults.push(format!("name {:?} is not [a-z0-9-]{{1,64}}", e.name));
        }
        if !plain(&e.display) {
            faults.push(format!(
                "display {:?} of {} is not [a-z0-9-]{{1,64}}",
                e.display, e.name
            ));
        }
        if !seen_names.insert(e.name.as_str()) {
            faults.push(format!("name {} stands twice", e.name));
        }
        if !seen_display.insert(e.display.as_str()) {
            faults.push(format!("display {} stands twice", e.display));
        }
        if names.contains(e.display.as_str()) {
            faults.push(format!(
                "display {} of {} equals the name of an entry",
                e.display, e.name
            ));
        }
        if let Some(p) = &e.path {
            let bad = p.is_absolute()
                || p.components().any(|c| !matches!(c, Component::Normal(_)))
                || p.to_string_lossy().chars().any(char::is_control);
            if bad {
                faults.push(format!(
                    "path of {} must be relative, without `..` and without a control character",
                    e.name
                ));
            }
        }
    }
    if faults.is_empty() {
        Ok(table.repo)
    } else {
        Err(faults)
    }
}

/// Where `entry` is checked out: the first root under which the folder exists AND whose resolved target still lies below that (resolved) root (a link inside a
/// root cannot lead out of it). None when it is nowhere.
#[must_use]
pub fn resolve(entry: &Entry, roots: &[PathBuf]) -> Option<PathBuf> {
    let rel = entry
        .path
        .clone()
        .unwrap_or_else(|| PathBuf::from(&entry.name));
    for root in roots {
        let Ok(base) = fs::canonicalize(root) else {
            continue;
        };
        let Ok(target) = fs::canonicalize(root.join(&rel)) else {
            continue;
        };
        if target.starts_with(&base) && target.is_dir() {
            return Some(target);
        }
    }
    None
}

/// The checkouts the table names, by GitHub repo name (what `patch-local` takes first).
#[must_use]
pub fn linked_paths(entries: &[Entry], roots: &[PathBuf]) -> BTreeMap<String, PathBuf> {
    entries
        .iter()
        .filter_map(|e| resolve(e, roots).map(|p| (e.name.clone(), p)))
        .collect()
}

/// The table of this build and the roots of the data file, for `patch-local`.
///
/// # Errors
/// The faults of the table or of the roots data.
pub fn shipped() -> Result<(Vec<Entry>, Vec<PathBuf>), Vec<String>> {
    let roots: RootsFile =
        toml::from_str(ROOTS).map_err(|e| vec![format!("the roots data does not parse: {e}")])?;
    Ok((parse(TABLE)?, roots.roots))
}

/// What a `view` run did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Viewed {
    /// Links made or kept: display, target.
    pub linked: Vec<(String, PathBuf)>,
    /// Entries with no checkout on this machine.
    pub missing: Vec<String>,
    /// Links of an earlier run that the table no longer names, removed.
    pub removed: Vec<String>,
}

/// True when `path` or a parent of it holds a `.git`.
fn in_work_tree(path: &Path) -> bool {
    path.ancestors().any(|d| d.join(".git").exists())
}

/// Makes the view in `folder`.
///
/// # Errors
/// A refusal text: the folder lies in a git work tree, is not empty and not made by this command, holds a real file or folder where a link must stand.
pub fn view(entries: &[Entry], roots: &[PathBuf], folder: &Path) -> Result<Viewed, String> {
    fs::create_dir_all(folder).map_err(|e| format!("cannot make {}: {e}", folder.display()))?;
    let folder = fs::canonicalize(folder)
        .map_err(|e| format!("cannot resolve {}: {e}", folder.display()))?;
    if in_work_tree(&folder) {
        return Err(format!(
            "{} is inside a git work tree: the view is links only and never committed",
            folder.display()
        ));
    }
    let marker = folder.join(MARKER);
    let empty = fs::read_dir(&folder)
        .map_err(|e| format!("cannot read {}: {e}", folder.display()))?
        .next()
        .is_none();
    if !empty && !marker.is_file() {
        return Err(format!(
            "{} is not empty and carries no {MARKER}: it is not a view folder of this command",
            folder.display()
        ));
    }
    fs::write(
        &marker,
        "Made by `fs-release-chain repo-links view`: links only, never commit here.\n",
    )
    .map_err(|e| format!("cannot write the marker: {e}"))?;
    let mut done = Viewed::default();
    let wanted: BTreeSet<&str> = entries.iter().map(|e| e.display.as_str()).collect();
    // links of an earlier run that the table no longer names (only symlinks; a real file or folder is never touched)
    for item in fs::read_dir(&folder).map_err(|e| e.to_string())?.flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let is_link = item.file_type().is_ok_and(|t| t.is_symlink());
        if is_link && !wanted.contains(name.as_str()) {
            fs::remove_file(item.path()).map_err(|e| e.to_string())?;
            done.removed.push(name);
        }
    }
    for e in entries {
        let Some(target) = resolve(e, roots) else {
            done.missing.push(e.name.clone());
            continue;
        };
        if target.to_string_lossy().chars().any(char::is_control) {
            done.missing.push(e.name.clone());
            continue;
        }
        let link = folder.join(&e.display);
        match fs::symlink_metadata(&link) {
            Ok(m) if m.file_type().is_symlink() => {
                fs::remove_file(&link).map_err(|e| e.to_string())?;
            }
            Ok(_) => {
                return Err(format!(
                    "{} is a real file or folder, not a link: nothing is removed",
                    link.display()
                ));
            }
            Err(_) => {}
        }
        symlink(&target, &link)?;
        done.linked.push((e.display.clone(), target));
    }
    Ok(done)
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link)
        .map_err(|e| format!("cannot link {}: {e}", link.display()))
}

#[cfg(not(unix))]
fn symlink(_target: &Path, link: &Path) -> Result<(), String> {
    Err(format!(
        "cannot link {}: the view is made on Linux only",
        link.display()
    ))
}

/// `repo-links check` and `repo-links view`: exit 0 DONE, 1 RED.
pub(crate) fn run(args: &RepoLinksArgs) -> i32 {
    let (entries, roots) = match shipped() {
        Ok(v) => v,
        Err(faults) => {
            for f in faults {
                println!("RED repo-links {f}");
            }
            return 1;
        }
    };
    match &args.what {
        What::Check => {
            let linked = linked_paths(&entries, &roots);
            for e in &entries {
                match linked.get(&e.name) {
                    Some(p) => println!("{} ({}): {}", e.display, e.name, p.display()),
                    None => println!("{} ({}): no checkout on this machine", e.display, e.name),
                }
            }
            println!(
                "DONE repo-links {} entries, {} checked out",
                entries.len(),
                linked.len()
            );
            0
        }
        What::View { folder } => match view(&entries, &roots, folder) {
            Ok(done) => {
                for (display, target) in &done.linked {
                    println!("linked {display}: {}", target.display());
                }
                for name in &done.missing {
                    println!("missing {name} (no checkout on this machine)");
                }
                for name in &done.removed {
                    println!("removed {name} (no longer in the table)");
                }
                println!(
                    "DONE repo-links {} links in {}",
                    done.linked.len(),
                    folder.display()
                );
                0
            }
            Err(why) => {
                println!("RED repo-links {why}");
                1
            }
        },
    }
}
