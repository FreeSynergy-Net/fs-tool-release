//! Pattern: Specification (command of the gate `pointers`).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use super::map::Map;
use super::text::expected;
use super::workspace::{add_glob, find, has_glob, version};

#[derive(Args, Debug)]
pub struct PointersArgs {
    /// The checkout of the repo that owns the new crates (a workspace).
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The repo name of the checkout (default: `GITHUB_REPOSITORY` without the owner, else the folder name).
    #[arg(long)]
    repo: Option<String>,
    /// The map (default: `<dir>/data/rename-stage2-map.toml`; in another repo pass the copy of fs-tool-release).
    #[arg(long)]
    map: Option<PathBuf>,
    /// Produce the members (files and the `members` glob) instead of checking them.
    #[arg(long)]
    write: bool,
}

/// The files every published row of `repo` should have: (path in the checkout, text).
fn wanted(root: &Path, map: &Map, repo: &str) -> Result<Vec<(String, String)>, String> {
    let rows = map.of_repo(repo);
    if rows.is_empty() {
        return Ok(Vec::new()); // nothing published here: no workspace version is needed
    }
    let ver = version(root)?;
    let mut out = Vec::new();
    for p in rows {
        let (dir, feats) = find(root, &p.new, &map.data.members_dir)?;
        for (rel, text) in expected(p, &map.data, &ver, &dir, &feats) {
            out.push((format!("{}/{}/{rel}", map.data.members_dir, p.old), text));
        }
    }
    Ok(out)
}

/// The red lines of the gate (empty = green).
///
/// # Errors
/// The map or the workspace cannot be read.
pub fn check(root: &Path, map: &Map, repo: &str) -> Result<Vec<String>, String> {
    let mut red = Vec::new();
    for (rel, text) in wanted(root, map, repo)? {
        match fs::read_to_string(root.join(&rel)) {
            Err(_) => red.push(format!("red: [pointers] `{rel}` is missing (a published old name needs its generated pointer member: `fs-release check-pointers --write`)")),
            Ok(have) if have != text => red.push(format!("red: [pointers] `{rel}` differs from the generated text (edited by hand or stale): `fs-release check-pointers --write`")),
            Ok(_) => {}
        }
    }
    let mine: BTreeSet<String> = map.of_repo(repo).iter().map(|p| p.old.clone()).collect();
    if let Ok(entries) = fs::read_dir(root.join(&map.data.members_dir)) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !mine.contains(&name) {
                red.push(format!("red: [pointers] `{}/{name}` is no published row of `{repo}` in the map (a stray member)", map.data.members_dir));
            }
        }
    }
    if !mine.is_empty() && !has_glob(root, &map.data.members_dir)? {
        red.push(format!(
            "red: [pointers] the workspace `members` lacks \"{}/*\"",
            map.data.members_dir
        ));
    }
    Ok(red)
}

/// Write the members of `repo`; returns the files written.
///
/// # Errors
/// The map or workspace cannot be read, a file cannot be written.
pub fn write(root: &Path, map: &Map, repo: &str) -> Result<Vec<String>, String> {
    let files = wanted(root, map, repo)?;
    let mut done = Vec::new();
    for (rel, text) in files {
        let path = root.join(&rel);
        fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| format!("{rel}: {e}"))?;
        done.push(rel);
    }
    if !done.is_empty() && add_glob(root, &map.data.members_dir)? {
        done.push("Cargo.toml (members)".into());
    }
    Ok(done)
}

#[must_use]
pub fn run(a: &PointersArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("fs-release check-pointers: {e}");
            2
        }
    }
}

fn repo_name(a: &PointersArgs) -> String {
    a.repo
        .clone()
        .or_else(|| {
            std::env::var("GITHUB_REPOSITORY")
                .ok()
                .map(|r| r.rsplit('/').next().unwrap_or_default().to_string())
        })
        .filter(|r| !r.is_empty())
        .or_else(|| {
            fs::canonicalize(&a.dir)
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        })
        .unwrap_or_default()
}

fn go(a: &PointersArgs) -> Result<i32, String> {
    if !a.dir.is_dir() {
        return Err(format!("{} is not a directory", a.dir.display()));
    }
    let map = Map::load(
        &a.map
            .clone()
            .unwrap_or_else(|| a.dir.join("data/rename-stage2-map.toml")),
    )?;
    let repo = repo_name(a);
    if a.write {
        for f in write(&a.dir, &map, &repo)? {
            println!("wrote {f}");
        }
        return Ok(0);
    }
    let red = check(&a.dir, &map, &repo)?;
    for l in &red {
        println!("{l}");
    }
    println!(
        "pointers: {repo}: {} published rows, {} findings",
        map.of_repo(&repo).len(),
        red.len()
    );
    Ok(i32::from(!red.is_empty()))
}
