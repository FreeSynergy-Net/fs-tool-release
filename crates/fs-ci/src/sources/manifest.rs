//! Pattern: Specification (gates 2 and 3 over the committed manifests: no git dependency on an own repo in a library; no `[patch]`, `[replace]`, `paths` or `path =` onto a neighbour).

use std::path::{Component, Path};

use toml::{Table, Value};

use super::model::{is_blinc, is_own_url, Finding, Gate, Kind};
use super::own::Own;

const KINDS: [&str; 3] = ["dependencies", "build-dependencies", "dev-dependencies"];

/// Findings of one `Cargo.toml` (`rel` = path relative to the checkout root).
pub(crate) fn check_manifest(text: &str, rel: &Path, kind: Kind, own: &Own) -> Vec<Finding> {
    let file = rel.display().to_string();
    let doc: Table = match text.parse() {
        Ok(d) => d,
        Err(e) => {
            return vec![Finding::new(
                Gate::Patch,
                file,
                format!("the manifest cannot be parsed: {e}"),
            )]
        }
    };
    let mut out = Vec::new();
    for (table, deps) in dep_tables(&doc) {
        for (name, spec) in deps {
            out.extend(path_escape(name, spec, rel, &file));
            if kind == Kind::Library && table != "dev-dependencies" {
                out.extend(own_git(name, spec, &file, table));
            }
        }
    }
    out.extend(patch_findings(&doc, rel, &file, own));
    out
}

/// Findings of a `.cargo/config(.toml)`: `[patch]` as above, and any `paths` override.
pub(crate) fn check_config(text: &str, rel: &Path, own: &Own) -> Vec<Finding> {
    let file = rel.display().to_string();
    let Ok(doc) = text.parse::<Table>() else {
        return vec![Finding::new(
            Gate::Patch,
            file,
            "the cargo config cannot be parsed",
        )];
    };
    let mut out = patch_findings(&doc, rel, &file, own);
    if doc.contains_key("paths") {
        out.push(Finding::new(
            Gate::Patch,
            &file,
            "`paths` overrides crates by a directory (a neighbour repo): never committed",
        ));
    }
    out
}

/// Every dependency table of a manifest: `[..dependencies]`, `[workspace.dependencies]`, `[target.*.…dependencies]`.
fn dep_tables(doc: &Table) -> Vec<(&'static str, &Table)> {
    let mut roots: Vec<&Table> = vec![doc];
    if let Some(Value::Table(w)) = doc.get("workspace") {
        roots.push(w);
    }
    if let Some(Value::Table(t)) = doc.get("target") {
        roots.extend(t.values().filter_map(Value::as_table));
    }
    let mut v = Vec::new();
    for r in roots {
        for k in KINDS {
            if let Some(Value::Table(d)) = r.get(k) {
                v.push((k, d));
            }
        }
    }
    v
}

/// The dependency entry as a table, with the real crate name (`package = ".."` renames).
fn real_name<'a>(name: &'a str, spec: &'a Value) -> &'a str {
    spec.get("package").and_then(Value::as_str).unwrap_or(name)
}

fn own_git(name: &str, spec: &Value, file: &str, table: &str) -> Option<Finding> {
    let git = spec.get("git")?.as_str()?;
    let real = real_name(name, spec);
    (is_own_url(git) && !is_blinc(real)).then(|| {
        Finding::new(Gate::GitDep, file, format!("`{name}` in [{table}] is a git dependency on an own repo (`{git}`): a library takes own crates from the registry `freesynergy`"))
    })
}

/// A `path =` that leaves the checkout (a neighbour repo); a path inside the checkout (a workspace member) is fine.
fn path_escape(name: &str, spec: &Value, rel: &Path, file: &str) -> Option<Finding> {
    let path = spec.get("path")?.as_str()?;
    leaves_root(rel.parent().unwrap_or(Path::new("")), path).then(|| {
        Finding::new(
            Gate::Patch,
            file,
            format!("`{name}` has `path = \"{path}\"` outside the checkout (a neighbour repo)"),
        )
    })
}

/// Lexical check: does `base/path` climb above the root of the checkout?
fn leaves_root(base: &Path, path: &str) -> bool {
    let p = Path::new(path);
    if p.is_absolute() {
        return true;
    }
    let mut depth: i64 = 0;
    for c in base.join(p).components() {
        match c {
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => depth += 1,
            _ => {}
        }
        if depth < 0 {
            return true;
        }
    }
    false
}

/// `[patch.*]` and `[replace]`: red when an entry names an own crate, an own git repo, a path outside the checkout, or the registry `freesynergy` itself.
fn patch_findings(doc: &Table, rel: &Path, file: &str, own: &Own) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(Value::Table(p)) = doc.get("patch") {
        for (source, entries) in p {
            let own_source = source == "freesynergy" || is_own_url(source);
            if let Value::Table(entries) = entries {
                for (name, spec) in entries {
                    if own_source || patched_own(name, spec, rel, own) {
                        out.push(Finding::new(Gate::Patch, file, format!("[patch.{source}] replaces `{name}`: a patch is never committed (patch file outside the repo, `cargo --config`)")));
                    }
                }
            }
        }
    }
    if let Some(Value::Table(r)) = doc.get("replace") {
        for (name, spec) in r {
            if patched_own(name, spec, rel, own)
                || own.is_name(name.split(':').next().unwrap_or(name))
            {
                out.push(Finding::new(
                    Gate::Patch,
                    file,
                    format!("[replace] `{name}`: never committed"),
                ));
            }
        }
    }
    out
}

fn patched_own(name: &str, spec: &Value, rel: &Path, own: &Own) -> bool {
    let crate_name = real_name(name, spec);
    if is_blinc(crate_name) {
        return false;
    }
    let git_own = spec
        .get("git")
        .and_then(Value::as_str)
        .is_some_and(is_own_url);
    let path_out = spec
        .get("path")
        .and_then(Value::as_str)
        .is_some_and(|p| leaves_root(rel.parent().unwrap_or(Path::new("")), p));
    own.is_name(crate_name) || git_own || path_out
}
