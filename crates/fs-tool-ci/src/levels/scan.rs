//! Pattern: Visitor (walks the crates of a checkout and reports, per crate, which direct edges skip a layer and which `pub use` reach into another layer).

use std::fs;
use std::path::{Path, PathBuf};

use super::data::{Data, Kind};
use crate::repo_graph::{Data as Graph, Repo};

/// One crate breaking one rule against one target: where the first hit is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub krate: String,
    pub kind: Kind,
    /// The crate the edge goes to, or whose items are re-exported.
    pub target: String,
    /// `file` (an edge) or `file:line` (a re-export), relative to the checkout.
    pub place: String,
    /// The repo and layer of the target, for the report line.
    pub target_repo: String,
    pub target_layer: u32,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_symlink() || name == "target" || name.starts_with('.') {
            continue;
        }
        if kind.is_dir() {
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn read_manifest(manifest: &Path) -> Option<toml::Table> {
    fs::read_to_string(manifest).ok()?.parse().ok()
}

/// The crates a manifest depends on directly in the normal and build tables (also under `[target.*]`; dev dependencies do not count); a `package` rename names the crate.
fn dependency_crates(doc: &toml::Table) -> Vec<String> {
    let mut holders: Vec<&toml::Table> = vec![doc];
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        holders.extend(targets.values().filter_map(toml::Value::as_table));
    }
    let mut out = Vec::new();
    for h in holders {
        for kind in ["dependencies", "build-dependencies"] {
            let Some(table) = h.get(kind).and_then(toml::Value::as_table) else {
                continue;
            };
            for (key, v) in table {
                let name = v
                    .get("package")
                    .and_then(toml::Value::as_str)
                    .unwrap_or(key);
                out.push(name.to_string());
            }
        }
    }
    out
}

/// The nearest crate of a file: the folder with a `Cargo.toml` that has a `[package]`.
fn owner_of(file: &Path, crates: &[(PathBuf, String)]) -> Option<String> {
    crates
        .iter()
        .filter(|c| file.starts_with(&c.0))
        .max_by_key(|c| c.0.components().count())
        .map(|c| c.1.clone())
}

/// The first path segment of a `pub use` line as a crate name (`fs_core_time::X` gives `fs-core-time`), or `None` when the line is no re-export of another crate.
#[must_use]
pub fn reexported_crate(line: &str) -> Option<String> {
    let code = line.trim_start();
    if code.starts_with("//") {
        return None;
    }
    let rest = code.strip_prefix("pub use ")?.trim_start();
    let rest = rest.strip_prefix("::").unwrap_or(rest);
    let first: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if first.is_empty() || ["crate", "self", "super"].contains(&first.as_str()) {
        return None;
    }
    Some(first.replace('_', "-"))
}

fn is_source_of_a_crate(rel: &Path) -> bool {
    !rel.components().any(|c| {
        matches!(
            c.as_os_str().to_str(),
            Some("tests" | "examples" | "benches")
        )
    })
}

/// The target of a crate of the list that sits on another layer than `me`, with its repo.
fn other_layer<'a>(graph: &'a Graph, me: &Repo, krate: &str) -> Option<&'a Repo> {
    graph
        .owner(krate)
        .filter(|to| to.name != me.name && to.layer != me.layer)
}

/// Every skip-level edge and every re-export of the checkout of the repo `repo`, once per (crate, kind, target).
///
/// # Errors
/// The repo is not in the repo list, or the checkout cannot be read.
pub fn findings(
    data: &Data,
    graph: &Graph,
    repo: &str,
    root: &Path,
) -> Result<Vec<Finding>, String> {
    let me = graph
        .get(repo)
        .ok_or_else(|| format!("{repo}: not in the repo list (data/repo-graph.toml)"))?;
    if !root.is_dir() {
        return Err(root.display().to_string());
    }
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    let crates: Vec<(PathBuf, String)> = files
        .iter()
        .filter(|f| f.file_name().is_some_and(|n| n == "Cargo.toml"))
        .filter_map(|m| {
            let doc = read_manifest(m)?;
            let name = doc.get("package")?.get("name")?.as_str()?.to_string();
            Some((m.parent()?.to_path_buf(), name))
        })
        .collect();
    let rel = |p: &Path| p.strip_prefix(root).unwrap_or(p).display().to_string();
    let mut out: Vec<Finding> = Vec::new();
    let mut add = |krate: &str, kind: Kind, target: &str, place: String, to: &Repo| {
        if !out
            .iter()
            .any(|f| f.krate == krate && f.kind == kind && f.target == target)
        {
            out.push(Finding {
                krate: krate.to_string(),
                kind,
                target: target.to_string(),
                place,
                target_repo: to.name.clone(),
                target_layer: to.layer,
            });
        }
    };
    for f in &files {
        let Some(krate) = owner_of(f, &crates) else {
            continue;
        };
        if f.file_name().is_some_and(|n| n == "Cargo.toml") {
            let Some(doc) = read_manifest(f) else {
                return Err(rel(f));
            };
            for dep in dependency_crates(&doc) {
                if data.is_foundation(&dep) {
                    continue;
                }
                if let Some(to) = graph
                    .owner(&dep)
                    .filter(|to| to.name != me.name && me.layer > to.layer + 1)
                {
                    add(&krate, Kind::SkipEdge, &dep, rel(f), to);
                }
            }
        } else if f.extension().is_some_and(|e| e == "rs")
            && is_source_of_a_crate(f.strip_prefix(root).unwrap_or(f))
        {
            let text = fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
            for (n, line) in text.lines().enumerate() {
                if let Some(target) = reexported_crate(line) {
                    if let Some(to) = other_layer(graph, me, &target) {
                        add(
                            &krate,
                            Kind::ReExport,
                            &target,
                            format!("{}:{}", rel(f), n + 1),
                            to,
                        );
                    }
                }
            }
        }
    }
    out.sort();
    Ok(out)
}
