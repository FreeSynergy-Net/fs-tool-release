//! Pattern: Builder (the members of a checkout, built from its manifests and files; `cargo metadata` is not used, it would run what the checkout configures).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::frozen;
use crate::names::{CrateName, Reason, SourcePath};
use crate::subject::{Member, SourceFile};

/// A manifest is a regular file: a link (or a pipe) is not read, its target would show up in the parse error.
fn table(path: &Path) -> Result<Table, Reason> {
    let fail = |e: String| Reason(format!("{}: {e}", path.display()));
    let kind = fs::symlink_metadata(path).map_err(|e| fail(e.to_string()))?;
    if !kind.is_file() {
        return Err(fail("not a regular file (links are not read)".into()));
    }
    let text = fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
    toml::from_str(&text).map_err(|e| fail(e.to_string()))
}

fn strings<'a>(t: Option<&'a Value>, key: &str) -> impl Iterator<Item = &'a str> {
    t.and_then(|v| v.get(key))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// The directory, when it lies inside the checkout (a link out of it is not followed).
fn inside(root: &Path, dir: &Path) -> Option<PathBuf> {
    let real = dir.canonicalize().ok()?;
    real.starts_with(root).then_some(real)
}

pub(crate) fn members(dir: &Path) -> Result<Vec<Member>, Reason> {
    let root = dir
        .canonicalize()
        .map_err(|e| Reason(format!("{}: {e}", dir.display())))?;
    let top = table(&root.join("Cargo.toml"))?;
    let workspace = top.get("workspace");
    let mut dirs = BTreeSet::new();
    if top.contains_key("package") {
        dirs.insert(root.clone());
    }
    let excluded: Vec<PathBuf> = strings(workspace, "exclude")
        .map(|e| root.join(e))
        .collect();
    for pattern in strings(workspace, "members") {
        let full = format!(
            "{}/{pattern}",
            glob::Pattern::escape(&root.to_string_lossy())
        );
        let paths = glob::glob(&full).map_err(|e| Reason(format!("member {pattern}: {e}")))?;
        for path in paths.flatten() {
            if path.join("Cargo.toml").is_file() && !excluded.iter().any(|e| path.starts_with(e)) {
                dirs.extend(inside(&root, &path));
            }
        }
    }
    let shared = workspace.and_then(|w| w.get("dependencies"));
    let frozen = frozen::folders(&root);
    dirs.iter()
        .map(|d| member(&root, d, shared, &frozen))
        .collect()
}

fn member(
    root: &Path,
    dir: &Path,
    shared: Option<&Value>,
    frozen: &[PathBuf],
) -> Result<Member, Reason> {
    let manifest = table(&dir.join("Cargo.toml"))?;
    let name = manifest
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .ok_or_else(|| Reason(format!("{}: package without a name", dir.display())))?;
    let mut renames = BTreeMap::new();
    renamed(&manifest, shared, &mut renames);
    for target in manifest
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(|t| t.values())
        .filter_map(Value::as_table)
    {
        renamed(target, shared, &mut renames);
    }
    Ok(Member {
        name: CrateName(name.to_owned()),
        library: manifest.contains_key("lib") || dir.join("src/lib.rs").is_file(),
        sources: files(root, &dir.join("src"), frozen)?,
        tests: files(root, &dir.join("tests"), frozen)?,
        renames,
    })
}

fn renamed(manifest: &Table, shared: Option<&Value>, into: &mut BTreeMap<String, String>) {
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(deps) = manifest.get(section).and_then(Value::as_table) else {
            continue;
        };
        for (alias, spec) in deps {
            let own = spec.get("package");
            let inherited = spec
                .get("workspace")
                .and_then(|_| shared?.get(alias)?.get("package"));
            if let Some(package) = own.or(inherited).and_then(Value::as_str) {
                into.insert(alias.replace('-', "_"), package.replace('-', "_"));
            }
        }
    }
}

/// All `.rs` files below `base`, parsed. `generated/` and `*_capnp.rs` are left out, links are not followed.
fn files(root: &Path, base: &Path, frozen: &[PathBuf]) -> Result<Vec<SourceFile>, Reason> {
    let mut paths = Vec::new();
    walk(base, &mut paths)?;
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let shown = path.strip_prefix(root).unwrap_or(path).to_path_buf();
            let fail = |e: String| Reason(format!("{}: {e}", shown.display()));
            let text = fs::read_to_string(path).map_err(|e| fail(e.to_string()))?;
            let tree = syn::parse_file(&text).map_err(|e| fail(format!("does not parse: {e}")))?;
            Ok(SourceFile {
                module: module_of(path.strip_prefix(base).unwrap_or(path)),
                frozen: frozen.iter().any(|f| path.starts_with(f)),
                path: SourcePath(shown),
                tree,
            })
        })
        .collect()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), Reason> {
    match fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() => {}
        _ => return Ok(()),
    }
    let fail = |e: std::io::Error| Reason(format!("{}: {e}", dir.display()));
    for entry in fs::read_dir(dir).map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let kind = entry.file_type().map_err(fail)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if kind.is_dir() && name != "generated" {
            walk(&entry.path(), out)?;
        } else if kind.is_file()
            && entry.path().extension().is_some_and(|e| e == "rs")
            && !name.ends_with("_capnp.rs")
        {
            out.push(entry.path());
        }
    }
    Ok(())
}

fn module_of(relative: &Path) -> Vec<String> {
    let mut parts: Vec<String> = relative
        .with_extension("")
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if matches!(
        parts.last().map(String::as_str),
        Some("mod" | "lib" | "main")
    ) {
        parts.pop();
    }
    parts
}
