//! Pattern: Specification (the names a checkout's manifests and locks mention, and the denied ones among them).

use std::fs;
use std::path::{Path, PathBuf};

use super::data::Data;

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_symlink() {
            continue;
        }
        if kind.is_dir() {
            if name != "target" && name != ".git" {
                files(&p, out);
            }
        } else if name == "Cargo.toml" || name == "Cargo.lock" {
            out.push(p);
        }
    }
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
pub fn findings(data: &Data, dir: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    files(dir, &mut paths);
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
                .map(|a| {
                    a.iter()
                        .filter_map(|p| p.get("name")?.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default()
        } else {
            manifest_names(&doc)
        };
        let mut hit: Vec<String> = names.into_iter().filter(|n| data.denied(n)).collect();
        hit.sort();
        hit.dedup();
        out.extend(hit.into_iter().map(|n| format!("{rel}: {n}")));
    }
    Ok(out)
}
