//! Pattern: Specification (reading the manifests of a checkout: the package name and the dependency names, `package = "x"` resolved).

use std::fs;
use std::path::Path;

/// One Cargo.toml: its path inside the checkout, its `[package] name` and the crate names it depends on.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub rel: String,
    pub package: Option<String>,
    pub deps: Vec<String>,
}

const DEP_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// Every Cargo.toml of the checkout (not `target/`, `.git/`, nor test fixtures, which hold crates on purpose).
///
/// # Errors
/// A directory cannot be read or a manifest is not TOML.
pub fn manifests(root: &Path) -> Result<Vec<Manifest>, String> {
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

/// A scaffold file with a `[program]` table: the repo is a program (bare names allowed there).
#[must_use]
pub fn is_program(root: &Path) -> bool {
    fs::read_to_string(root.join("scaffold.toml"))
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .is_some_and(|t| t.contains_key("program"))
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<Manifest>) -> Result<(), String> {
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = e.map_err(|e| e.to_string())?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            if !matches!(name, "target" | ".git" | "fixtures" | "node_modules") {
                walk(root, &path, out)?;
            }
        } else if name == "Cargo.toml" {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let text = fs::read_to_string(&path).map_err(|e| format!("{rel}: {e}"))?;
            let table: toml::Table = text.parse().map_err(|e| format!("{rel}: not TOML ({e})"))?;
            out.push(Manifest {
                package: package_of(&table),
                deps: deps_of(&table),
                rel,
            });
        }
    }
    Ok(())
}

fn package_of(t: &toml::Table) -> Option<String> {
    t.get("package")?.get("name")?.as_str().map(str::to_string)
}

fn deps_of(t: &toml::Table) -> Vec<String> {
    let mut out = Vec::new();
    let mut tables: Vec<&toml::Table> = vec![t];
    if let Some(w) = t.get("workspace").and_then(toml::Value::as_table) {
        tables.push(w);
    }
    if let Some(targets) = t.get("target").and_then(toml::Value::as_table) {
        tables.extend(targets.values().filter_map(toml::Value::as_table));
    }
    for table in tables {
        for key in DEP_TABLES {
            if let Some(d) = table.get(key).and_then(toml::Value::as_table) {
                for (name, spec) in d {
                    let real = spec
                        .get("package")
                        .and_then(toml::Value::as_str)
                        .unwrap_or(name);
                    out.push(real.to_string());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
