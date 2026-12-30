//! Pattern: Specification – a release checkout may not depend on a frozen repo (the list is `data/frozen-repos.toml`, the ONE list of the guard).
//!
//! A dependency counts as one on a frozen repo when (1) its crate name is pinned to a frozen repo in `data/crate-owners-pinned.toml`
//! (a crate of a frozen repo), or (2) its `git` url or its `path` names a frozen repo, or (3) `Cargo.lock` holds a package whose name
//! or git source says so. Frozen module repos are sheet repos without crates, so (2) and (3) are the ways a pin on one shows up.
//! Where a file cannot be read or parsed the answer is no (fail closed), never "nothing found".

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use crate::frozen_repos::FrozenRepos;

/// The crate owners as data (shared with the index generator).
const OWNERS: &str = include_str!("../../../data/crate-owners-pinned.toml");

const DEP_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// Arguments of `check-frozen-dependency`.
#[derive(Args)]
pub struct FrozenDependencyArgs {
    /// The checkout of the release sha (the folder with the root `Cargo.toml`).
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
    /// The repo name of the checkout (`fs-kernel-types`): only crates that `data/crate-owners-pinned.toml` gives to THIS repo are its own and never
    /// red. Without it nothing is exempt (a fix release of a frozen repo names itself).
    #[arg(long)]
    pub repo: Option<String>,
}

/// Crate name to the repo name (without the owner) that carries it.
fn owners() -> Result<BTreeMap<String, String>, String> {
    let doc: toml::Table = OWNERS
        .parse()
        .map_err(|e| format!("crate-owners-pinned.toml: {e}"))?;
    let mut map = BTreeMap::new();
    for pin in doc
        .get("pin")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = pin.get("name").and_then(toml::Value::as_str);
        let repo = pin.get("repo").and_then(toml::Value::as_str);
        if let (Some(n), Some(r)) = (name, repo) {
            map.insert(n.to_owned(), r.rsplit('/').next().unwrap_or(r).to_owned());
        }
    }
    Ok(map)
}

/// The frozen repo a text names as a repo path segment (`/<repo>` followed by the end, `.git`, `/`, `#`, `?` or `@`), if any.
fn frozen_in<'a>(text: &str, frozen: &'a FrozenRepos) -> Option<&'a str> {
    let low = text.to_ascii_lowercase();
    frozen.repo.iter().map(|r| r.name.as_str()).find(|name| {
        let needle = format!("/{}", name.to_ascii_lowercase());
        low.match_indices(&needle).any(|(at, _)| {
            matches!(
                low[at + needle.len()..].chars().next(),
                None | Some('.' | '/' | '#' | '?' | '@' | '"')
            )
        }) || low == name.to_ascii_lowercase()
            || low.starts_with(&format!("{}/", name.to_ascii_lowercase()))
    })
}

/// Every dependency (key, value) of one manifest, all tables flattened.
fn dependencies(doc: &toml::Table) -> Vec<(String, toml::Value)> {
    let mut rows = Vec::new();
    let mut add = |t: Option<&toml::Value>| {
        if let Some(toml::Value::Table(t)) = t {
            rows.extend(t.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
    };
    for name in DEP_TABLES {
        add(doc.get(name));
    }
    add(doc.get("workspace").and_then(|w| w.get("dependencies")));
    add(doc.get("replace"));
    if let Some(toml::Value::Table(patches)) = doc.get("patch") {
        for source in patches.values() {
            add(Some(source));
        }
    }
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        for t in targets.values() {
            for name in DEP_TABLES {
                add(t.get(name));
            }
        }
    }
    rows
}

/// Every `Cargo.toml` below `dir` (not in `target` or `.git`). A folder that cannot be read, and a symbolic link below `dir` (cargo follows it, this walk does not), are errors.
fn manifests(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in entries {
        let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
        let kind = e
            .file_type()
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = e.file_name();
        if kind.is_symlink() && name != "target" && name != ".git" {
            return Err(format!(
                "{}: a symbolic link below the checkout (cargo follows it, the gate does not)",
                e.path().display()
            ));
        }
        if kind.is_dir() && name != "target" && name != ".git" {
            manifests(&e.path(), out)?;
        } else if kind.is_file() && name == "Cargo.toml" {
            out.push(e.path());
        }
    }
    Ok(())
}

/// Checks the checkout: one line per finding, empty = no dependency on a frozen repo. `repo` is the name of the checkout's own repo (its crates, as
/// the crate map gives them, are never red); a symbolic link below the checkout is an error.
///
/// # Errors
/// A manifest or the lock cannot be read or parsed, or the data does not parse (fail closed).
pub fn check_dir(
    dir: &Path,
    frozen: &FrozenRepos,
    repo: Option<&str>,
) -> Result<Vec<String>, String> {
    let owners = owners()?;
    let mut red = Vec::new();
    let mut files = Vec::new();
    manifests(dir, &mut files)?;
    if files.is_empty() {
        return Err(format!("{}: no Cargo.toml found", dir.display()));
    }
    // the packages of the checkout itself: a fix release of a frozen repo holds its own crates and is never red for them
    let mut own = BTreeSet::new();
    let mut has_binary = false;
    let mut docs = Vec::new();
    for f in &files {
        let text = fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let doc: toml::Table = text.parse().map_err(|e| format!("{}: {e}", f.display()))?;
        if let Some(n) = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
        {
            own.insert(n.to_owned());
        }
        has_binary |= doc.contains_key("bin")
            || (doc.contains_key("package")
                && f.parent().is_some_and(|d| {
                    d.join("src/main.rs").is_file() || d.join("src/bin").is_dir()
                }));
        docs.push((f, doc));
    }
    let own: BTreeSet<String> = own
        .into_iter()
        .filter(|n| repo.is_some_and(|r| owners.get(n).is_some_and(|o| o.eq_ignore_ascii_case(r))))
        .collect();
    for (f, doc) in &docs {
        for (key, value) in dependencies(doc) {
            let real = value
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(&key)
                .to_owned();
            let named = ["git", "path", "registry"]
                .iter()
                .filter_map(|k| value.get(k).and_then(toml::Value::as_str))
                .find_map(|u| frozen_in(u, frozen));
            let owner = owners
                .get(&real)
                .filter(|_| !own.contains(&real))
                .and_then(|r| frozen.find(r))
                .map(|r| r.name.as_str());
            if let Some(repo) = named.or(owner) {
                red.push(format!(
                    "{}: dependency `{real}` belongs to the frozen repo {repo}",
                    f.strip_prefix(dir).unwrap_or(f).display()
                ));
            }
        }
    }
    let lock = dir.join("Cargo.lock");
    if lock.is_file() {
        let text = fs::read_to_string(&lock).map_err(|e| format!("Cargo.lock: {e}"))?;
        let doc: toml::Table = text.parse().map_err(|e| format!("Cargo.lock: {e}"))?;
        for p in doc
            .get("package")
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = p.get("name").and_then(toml::Value::as_str).unwrap_or("?");
            let source = p.get("source").and_then(toml::Value::as_str).unwrap_or("");
            let owner = owners
                .get(name)
                .filter(|_| !own.contains(name))
                .and_then(|r| frozen.find(r))
                .map(|r| r.name.as_str());
            if let Some(repo) = frozen_in(source, frozen).or(owner) {
                red.push(format!(
                    "Cargo.lock: package `{name}` belongs to the frozen repo {repo}"
                ));
            }
        }
    }
    // Patch mode (a branch with `.fs/ci-patch.toml`) takes the tracked lock away in the CI workspace and makes its own later: nothing committed holds it, so a missing lock is no finding there (the manifests above are still read; main never has the file).
    let patch_mode = dir.join(".fs/ci-patch.toml").is_file();
    if !lock.is_file() && has_binary && !patch_mode {
        red.push("Cargo.lock is missing in a checkout with a binary: the dependencies of the release cannot be read".to_owned());
    }
    red.sort();
    red.dedup();
    Ok(red)
}

/// `check-frozen-dependency`: GREEN (exit 0), RED lines (exit 1), or a bad input (exit 2).
pub(crate) fn run(args: &FrozenDependencyArgs) -> i32 {
    let frozen = match FrozenRepos::shipped() {
        Ok(f) => f,
        Err(e) => {
            println!("RED check-frozen-dependency {e}");
            return 2;
        }
    };
    match check_dir(&args.dir, &frozen, args.repo.as_deref()) {
        Err(e) => {
            println!("RED check-frozen-dependency {e}");
            2
        }
        Ok(red) if red.is_empty() => {
            println!(
                "GREEN check-frozen-dependency no dependency on a frozen repo in {}",
                args.dir.display()
            );
            0
        }
        Ok(red) => {
            for r in &red {
                println!("RED check-frozen-dependency {r}");
            }
            1
        }
    }
}
