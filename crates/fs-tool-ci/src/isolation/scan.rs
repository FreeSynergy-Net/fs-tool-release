//! Pattern: Specification (the dependencies of every crate below a checkout, and the ones that point at a frontend crate).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::data::Data;

/// Every `Cargo.toml` below `dir`; a folder that cannot be read, or a link (cargo follows links), is an error, never a silent skip.
fn manifests(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for e in rd {
        let e = e.map_err(|e| format!("{}: {e}", dir.display()))?;
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let kind = e.file_type().map_err(|e| format!("{}: {e}", p.display()))?;
        let skipped = name == "target" || name == ".git";
        if kind.is_symlink() {
            if !skipped {
                return Err(format!(
                    "{}: a link (cargo follows links; no link in a checkout)",
                    p.display()
                ));
            }
        } else if kind.is_dir() {
            if !skipped {
                manifests(&p, out)?;
            }
        } else if name == "Cargo.toml" {
            out.push(p);
        }
    }
    Ok(())
}

/// The renames of the workspace roots (`alias = { package = "real-name" }` in `[workspace.dependencies]`): a member that says `alias.workspace = true` depends on the real name.
fn workspace_renames(doc: &toml::Table, out: &mut BTreeMap<String, BTreeSet<String>>) {
    let table = doc
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table);
    for (alias, v) in table.into_iter().flatten() {
        if let Some(p) = v.get("package").and_then(toml::Value::as_str) {
            out.entry(alias.clone()).or_default().insert(p.to_owned());
        }
    }
}

/// The crate names a package depends on: the keys and `package` renames of the dependency tables, also under `[target.*]`, and the real name behind a workspace alias.
fn dependency_names(
    doc: &toml::Table,
    renames: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut holders: Vec<&toml::Table> = vec![doc];
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        holders.extend(targets.values().filter_map(toml::Value::as_table));
    }
    let mut names = Vec::new();
    for h in holders {
        for kind in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(t) = h.get(kind).and_then(toml::Value::as_table) {
                for (key, v) in t {
                    names.push(key.clone());
                    if let Some(p) = v.get("package").and_then(toml::Value::as_str) {
                        names.push(p.to_owned());
                    }
                    if v.get("workspace").and_then(toml::Value::as_bool) == Some(true) {
                        // one alias may mean different packages in different roots of the checkout: every one of them counts
                        if let Some(real) = renames.get(key) {
                            names.extend(real.iter().cloned());
                        }
                    }
                }
            }
        }
    }
    names
}

/// The findings of one checkout: one line per backend crate and frontend dependency.
///
/// # Errors
/// The path of a file that cannot be read or parsed.
pub fn findings(data: &Data, dir: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    manifests(dir, &mut paths)?;
    paths.sort();
    let mut docs = Vec::new();
    let mut renames = BTreeMap::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let doc: toml::Table = text
            .parse()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        workspace_renames(&doc, &mut renames);
        docs.push((path, doc));
    }
    let mut out = Vec::new();
    for (path, doc) in docs {
        // a manifest with no [package] (a workspace root) has no crate of its own: its members are judged in their own file
        let Some(own) = doc
            .get("package")
            .and_then(|p| p.get("name"))
            .and_then(toml::Value::as_str)
        else {
            continue;
        };
        if data.is_frontend(own) {
            continue;
        }
        let rel = path
            .strip_prefix(dir)
            .unwrap_or(&path)
            .display()
            .to_string();
        let mut seen = Vec::new();
        for name in dependency_names(&doc, &renames) {
            if data.is_frontend(&name) && !seen.contains(&name) {
                out.push(format!("{rel}: {own} depends on the frontend crate {name}"));
                seen.push(name);
            }
        }
    }
    Ok(out)
}
