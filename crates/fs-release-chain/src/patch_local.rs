//! Pattern: Facade over a small pure core (`wanted`, `find`, `render`): `patch-local` writes the cargo config that lets a build on this
//! machine use the neighbour checkouts instead of the index, for exactly the crates it found. Nothing in the repo is changed.
//!
//! The file is written OUTSIDE every git work tree (the gates refuse a path patch in a committed file); a neighbour that is missing or
//! stands in more than one checkout is named and stays on the index.

use clap::Args;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

/// The checkout roots as data (`data/patch-local-roots.toml`).
pub(crate) const ROOTS: &str = include_str!("../../../data/patch-local-roots.toml");

/// Arguments of `patch-local`.
#[derive(Args)]
pub struct PatchLocalArgs {
    /// A crate folder or a repo folder (with a workspace): its `fs-*` dependencies are looked up.
    pub folder: PathBuf,
    /// The cargo config file to write (default `<out_folder of the data file>/patch-local-<folder name>.toml`); never inside a git work tree.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// A root to look in instead of the data list (repeatable). Pass the folder of your own session: the default roots hold every session's clones (`.scratch` at depth 3), which makes most crates ambiguous.
    #[arg(long = "root")]
    pub roots: Vec<PathBuf>,
}

#[derive(Deserialize)]
pub(crate) struct RootsFile {
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) depth: usize,
    /// where the default output file goes (outside every git work tree)
    pub(crate) out_folder: PathBuf,
}

/// What `find` knows about the wanted crates.
#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    /// crate name to the folder of the one checkout that holds it
    pub patched: BTreeMap<String, PathBuf>,
    /// crates no checkout holds
    pub missing: Vec<String>,
    /// crates more than one checkout holds (name, the folders): not patched, nothing is guessed
    pub ambiguous: Vec<(String, Vec<PathBuf>)>,
    /// crates whose only checkout has a control character in its path: not patched (a path is never trusted to be plain text)
    pub refused: Vec<String>,
}

fn package_name(manifest: &Path) -> Option<String> {
    let text = fs::read_to_string(manifest).ok()?;
    let value: toml::Table = text.parse().ok()?;
    value
        .get("package")?
        .get("name")?
        .as_str()
        .map(str::to_owned)
}

fn manifests_of(folder: &Path) -> Vec<PathBuf> {
    let mut out = vec![folder.join("Cargo.toml")];
    if let Ok(entries) = fs::read_dir(folder.join("crates")) {
        let mut dirs: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        dirs.sort();
        out.extend(dirs.into_iter().map(|d| d.join("Cargo.toml")));
    }
    out.retain(|m| m.is_file());
    out
}

/// A crate name is `[a-z0-9_-]+`: nothing else is ever written as a key of the cargo config (a quoted key may hold a newline,
/// and a newline writes a line of its own, such as `[build] rustc-wrapper`, which cargo runs).
#[must_use]
pub fn is_crate_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn dependency_names(table: &toml::Table, out: &mut BTreeSet<String>) {
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(t) = table.get(key).and_then(toml::Value::as_table) {
            out.extend(
                t.keys()
                    .filter(|k| k.starts_with("fs-") && is_crate_name(k))
                    .cloned(),
            );
        }
    }
}

/// The `fs-*` crates the folder (a crate or a workspace) depends on, without its own packages.
pub fn wanted(folder: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut own = BTreeSet::new();
    for m in manifests_of(folder) {
        if let Some(n) = package_name(&m) {
            own.insert(n);
        }
        let Ok(text) = fs::read_to_string(&m) else {
            continue;
        };
        let Ok(table) = text.parse::<toml::Table>() else {
            continue;
        };
        dependency_names(&table, &mut names);
        if let Some(w) = table.get("workspace").and_then(toml::Value::as_table) {
            dependency_names(w, &mut names);
        }
    }
    names.retain(|n| !own.contains(n));
    names
}

/// Every folder under `root` down to `depth` levels that has a `Cargo.toml`, skipping `target` and hidden folders.
fn checkouts(root: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if root.join("Cargo.toml").is_file() {
        out.push(root.to_path_buf());
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n != "target" && !n.starts_with('.'))
        })
        .collect();
    dirs.sort();
    for d in dirs {
        checkouts(&d, depth - 1, out);
    }
}

/// Looks the wanted crates up in the checkouts under the roots (`depth` levels); a crate in two checkouts is ambiguous.
#[must_use]
pub fn find(wanted: &BTreeSet<String>, roots: &[PathBuf], depth: usize) -> Found {
    find_linked(wanted, roots, depth, &BTreeMap::new())
}

/// [`find`] with the checkouts the link table names (`repo name` to folder): a crate of a NAMED repo (the crate is called like the repo or `<repo>-<part>`) that
/// stands in more than one checkout is taken from the named one; every other double stays ambiguous (nothing is guessed).
#[must_use]
pub fn find_linked(
    wanted: &BTreeSet<String>,
    roots: &[PathBuf],
    depth: usize,
    linked: &BTreeMap<String, PathBuf>,
) -> Found {
    let mut places: Vec<PathBuf> = Vec::new();
    for r in roots {
        checkouts(r, depth, &mut places);
    }
    let mut holders: BTreeMap<String, BTreeSet<PathBuf>> = BTreeMap::new();
    for place in &places {
        for m in manifests_of(place) {
            if let Some(n) = package_name(&m).filter(|n| wanted.contains(n)) {
                if let Some(dir) = m.parent() {
                    holders.entry(n).or_default().insert(dir.to_path_buf());
                }
            }
        }
    }
    let mut found = Found {
        patched: BTreeMap::new(),
        missing: Vec::new(),
        ambiguous: Vec::new(),
        refused: Vec::new(),
    };
    for name in wanted {
        match holders.get(name) {
            None => found.missing.push(name.clone()),
            Some(dirs) if dirs.len() == 1 => {
                if let Some(d) = dirs.iter().next() {
                    if d.to_string_lossy().chars().any(char::is_control) {
                        found.refused.push(name.clone());
                    } else {
                        found.patched.insert(name.clone(), d.clone());
                    }
                }
            }
            Some(dirs) => {
                // the longest repo name that is the crate's own name or its prefix before a `-`
                let named = linked
                    .iter()
                    .filter(|(repo, _)| {
                        name == *repo
                            || name
                                .strip_prefix(repo.as_str())
                                .is_some_and(|r| r.starts_with('-'))
                    })
                    .max_by_key(|(repo, _)| repo.len())
                    .map(|(_, folder)| folder);
                let inside: Vec<&PathBuf> = named
                    .map(|f| dirs.iter().filter(|d| d.starts_with(f)).collect())
                    .unwrap_or_default();
                if let [one] = inside.as_slice() {
                    if one.to_string_lossy().chars().any(char::is_control) {
                        found.refused.push(name.clone());
                    } else {
                        found.patched.insert(name.clone(), (*one).clone());
                    }
                } else {
                    found
                        .ambiguous
                        .push((name.clone(), dirs.iter().cloned().collect()));
                }
            }
        }
    }
    found
}

/// The cargo config text: one `[patch.freesynergy]` line per patched crate (paths with `\` and `"` escaped).
#[must_use]
pub fn render(found: &Found) -> String {
    let mut s = String::from(
        "# Written by `fs-release-chain patch-local`; local only, never committed.\n[patch.freesynergy]\n",
    );
    for (name, dir) in &found.patched {
        // the path goes through the TOML writer (quote, backslash and every control character escaped); the name is a checked crate name
        let path = toml::Value::String(dir.to_string_lossy().into_owned()).to_string();
        let _ = writeln!(s, "{name} = {{ path = {path} }}");
    }
    s
}

/// True when `path` or a parent of it holds a `.git` (a git work tree).
#[must_use]
pub fn in_work_tree(path: &Path) -> bool {
    let mut dir = path.parent();
    while let Some(d) = dir {
        if d.join(".git").exists() {
            return true;
        }
        dir = d.parent();
    }
    false
}
