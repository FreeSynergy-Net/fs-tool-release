//! Pattern: Specification (the names a checkout's manifests and locks mention, and the denied ones among them).

use std::fs;
use std::path::{Path, PathBuf};

use super::data::Data;

/// Every `Cargo.toml` and `Cargo.lock` below `dir`. A folder that cannot be read, or a link (cargo follows links, so a member behind one would escape the
/// scan) is an error, never a silent skip.
fn files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in rd {
        let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let kind = e.file_type().map_err(|e| format!("{}: {e}", p.display()))?;
        if kind.is_symlink() {
            if name != "target" && name != ".git" {
                return Err(format!(
                    "{}: a link (cargo follows links; no link in a core repo)",
                    p.display()
                ));
            }
        } else if kind.is_dir() {
            if name != "target" && name != ".git" {
                files(&p, out)?;
            }
        } else if name == "Cargo.toml" || name == "Cargo.lock" {
            out.push(p);
        }
    }
    Ok(())
}

/// Every crate name a manifest mentions: its package, the keys and `package` renames of all dependency tables (also under `[target.*]` and `[workspace]`).
fn manifest_names(doc: &toml::Table) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(n) = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
    {
        names.push(n.to_string());
    }
    let mut tables: Vec<&toml::Table> = Vec::new();
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    let mut holders: Vec<&toml::Table> = vec![doc];
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        holders.extend(targets.values().filter_map(toml::Value::as_table));
    }
    for h in holders {
        tables.extend(kinds.iter().filter_map(|k| h.get(*k)?.as_table()));
    }
    tables.extend(
        doc.get("workspace")
            .and_then(|w| w.get("dependencies"))
            .and_then(toml::Value::as_table),
    );
    for t in tables {
        for (key, v) in t {
            names.push(key.clone());
            if let Some(p) = v.get("package").and_then(toml::Value::as_str) {
                names.push(p.to_string());
            }
        }
    }
    names
}

/// The findings of one checkout: `path: name` lines.
///
/// # Errors
/// The path of a file that cannot be read or parsed (no answer is no pass).
pub fn findings(data: &Data, dir: &Path, repo: &str) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    files(dir, &mut paths)?;
    if !dir.join("Cargo.lock").is_file() {
        let pending = data.lock_may_be_pending(repo) && lock_pending(&paths)?;
        if !pending {
            return Err(format!("{}: no Cargo.lock at the root (commit the lock: the check reads the whole tree through it)", dir.display()));
        }
    }
    paths.sort();
    let mut out = Vec::new();
    for path in paths {
        let rel = path
            .strip_prefix(dir)
            .unwrap_or(&path)
            .display()
            .to_string();
        let text = fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
        let doc: toml::Table = text.parse().map_err(|e| format!("{rel}: {e}"))?;
        let names: Vec<String> = if rel.ends_with("Cargo.lock") {
            doc.get("package")
                .and_then(toml::Value::as_array)
                .map_or_else(Vec::new, |a| {
                    a.iter()
                        .filter_map(|p| p.get("name")?.as_str().map(str::to_string))
                        .collect()
                })
        } else {
            manifest_names(&doc)
        };
        if rel.ends_with("Cargo.lock") {
            out.extend(own_twice(&doc).into_iter().map(|n| format!("{rel}: {n} (a crate of this workspace is locked a second time through a registry)")));
        }
        if !rel.ends_with("Cargo.lock") && data.is_kind(repo) {
            out.extend(super::kind::findings(&data.kind, &rel, &doc));
        }
        let mut hit: Vec<String> = names.into_iter().filter(|n| data.denied(n)).collect();
        hit.sort();
        hit.dedup();
        out.extend(hit.into_iter().map(|n| format!("{rel}: {n}")));
    }
    Ok(out)
}

/// Names that are locked twice, once without a source (a path crate, i.e. a member of the workspace) and once with a source (the registry copy of the same
/// crate): the build would then see the own crate twice.
fn own_twice(lock: &toml::Table) -> Vec<String> {
    let Some(toml::Value::Array(pkgs)) = lock.get("package") else {
        return Vec::new();
    };
    let mut local = std::collections::BTreeSet::new();
    let mut remote = std::collections::BTreeSet::new();
    for p in pkgs {
        let Some(name) = p.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        if p.get("source").is_some() {
            remote.insert(name.to_string());
        } else {
            local.insert(name.to_string());
        }
    }
    local.intersection(&remote).cloned().collect()
}

/// Whether a missing lock is excused: some manifest has a dependency from a named registry (`registry = "..."`, our own index), and a lock cannot be made honestly
/// while those neighbours are not released. Without such a dependency the lock can always be made, so its absence is an error.
fn lock_pending(paths: &[PathBuf]) -> Result<bool, String> {
    for path in paths.iter().filter(|p| p.ends_with("Cargo.toml")) {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc: toml::Table = text
            .parse()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if has_registry_dependency(&doc) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn has_registry_dependency(doc: &toml::Table) -> bool {
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    let mut holders: Vec<&toml::Table> = vec![doc];
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        holders.extend(targets.values().filter_map(toml::Value::as_table));
    }
    let mut tables: Vec<&toml::Table> = holders
        .iter()
        .flat_map(|h| kinds.iter().filter_map(|k| h.get(*k)?.as_table()))
        .collect();
    tables.extend(
        doc.get("workspace")
            .and_then(|w| w.get("dependencies"))
            .and_then(toml::Value::as_table),
    );
    tables
        .iter()
        .flat_map(|t| t.values())
        .any(|v| v.get("registry").is_some())
}

/// Whether the checkout has no root lock (so `run` can say "lock pending").
#[must_use]
pub fn lock_missing(dir: &Path) -> bool {
    !dir.join("Cargo.lock").is_file()
}
