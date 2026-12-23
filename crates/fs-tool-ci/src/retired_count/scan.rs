//! Pattern: Specification (the pure scan of the manifests and locks of ONE repo; the git reading sits in `run`).

use std::collections::BTreeSet;

use toml::Value;

/// What a hit is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HitKind {
    /// Something uses the old name: a dependency entry or a locked package from a registry.
    Consumer,
    /// The repo itself still holds a package with the old name (a pointer folder).
    PointerFolder,
}

/// One use of an old name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hit {
    /// The tracked file.
    pub file: String,
    /// The old crate name.
    pub name: String,
    /// Consumer or pointer folder.
    pub kind: HitKind,
}

const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

fn in_dependency_table(
    table: &Value,
    old: &BTreeSet<String>,
    file: &str,
    hits: &mut BTreeSet<Hit>,
) {
    let Some(table) = table.as_table() else {
        return;
    };
    for (key, spec) in table {
        let effective = spec.get("package").and_then(Value::as_str).unwrap_or(key);
        if old.contains(effective) {
            hits.insert(Hit {
                file: file.to_string(),
                name: effective.to_string(),
                kind: HitKind::Consumer,
            });
        }
    }
}

fn in_manifest_tables(doc: &Value, old: &BTreeSet<String>, file: &str, hits: &mut BTreeSet<Hit>) {
    for key in DEPENDENCY_TABLES {
        if let Some(table) = doc.get(key) {
            in_dependency_table(table, old, file, hits);
        }
    }
}

fn manifest(
    text: &str,
    old: &BTreeSet<String>,
    file: &str,
    hits: &mut BTreeSet<Hit>,
) -> Result<(), String> {
    let doc: Value = toml::from_str(text).map_err(|e| format!("{file}: not valid TOML: {e}"))?;
    if let Some(name) = doc
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
    {
        if old.contains(name) {
            hits.insert(Hit {
                file: file.to_string(),
                name: name.to_string(),
                kind: HitKind::PointerFolder,
            });
        }
    }
    in_manifest_tables(&doc, old, file, hits);
    if let Some(workspace) = doc.get("workspace") {
        if let Some(table) = workspace.get("dependencies") {
            in_dependency_table(table, old, file, hits);
        }
    }
    // `[patch.<source>]` tables hold dependencies; `[replace]` keys are `name:version`
    if let Some(patches) = doc.get("patch").and_then(Value::as_table) {
        for table in patches.values() {
            in_dependency_table(table, old, file, hits);
        }
    }
    if let Some(replaced) = doc.get("replace").and_then(Value::as_table) {
        for key in replaced.keys() {
            let name = key.split(':').next().unwrap_or(key);
            if old.contains(name) {
                hits.insert(Hit {
                    file: file.to_string(),
                    name: name.to_string(),
                    kind: HitKind::Consumer,
                });
            }
        }
    }
    if let Some(targets) = doc.get("target").and_then(Value::as_table) {
        for target in targets.values() {
            in_manifest_tables(target, old, file, hits);
        }
    }
    Ok(())
}

fn lock(
    text: &str,
    old: &BTreeSet<String>,
    file: &str,
    hits: &mut BTreeSet<Hit>,
) -> Result<(), String> {
    let doc: Value = toml::from_str(text).map_err(|e| format!("{file}: not valid TOML: {e}"))?;
    for package in doc
        .get("package")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(name) = package
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| old.contains(*n))
        else {
            continue;
        };
        // a package without a `source` is a member of this very repo: the pointer folder; any other is something a consumer pulls in
        let kind = if package.get("source").is_some() {
            HitKind::Consumer
        } else {
            HitKind::PointerFolder
        };
        hits.insert(Hit {
            file: file.to_string(),
            name: name.to_string(),
            kind,
        });
    }
    Ok(())
}

/// Scans the tracked files of one repo (`(path, text)`; only `Cargo.toml` and `Cargo.lock` by file name are read, at any depth).
///
/// # Errors
/// A manifest or lock that is not valid TOML: it is never counted as clean.
pub fn scan_repo(files: &[(String, String)], old: &BTreeSet<String>) -> Result<Vec<Hit>, String> {
    let mut hits = BTreeSet::new();
    for (path, text) in files {
        match path.rsplit('/').next().unwrap_or(path) {
            "Cargo.toml" => manifest(text, old, path, &mut hits)?,
            "Cargo.lock" => lock(text, old, path, &mut hits)?,
            _ => {}
        }
    }
    Ok(hits.into_iter().collect())
}
