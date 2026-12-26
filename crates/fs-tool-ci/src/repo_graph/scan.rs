//! Pattern: Specification (what the manifests and the lock of a checkout say about the repo graph).

use std::collections::BTreeSet;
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

/// One dependency a manifest declares: the crate it names (the `package` rename when there is one) and whether it is bound to a place of this checkout.
struct Dep {
    krate: String,
    local: bool,
}

/// The dependency tables of a manifest: the three kinds at the top and under `[target.*]`, and `[workspace.dependencies]`.
fn dep_tables(doc: &toml::Table) -> Vec<&toml::Table> {
    let kinds = ["dependencies", "dev-dependencies", "build-dependencies"];
    let mut holders: Vec<&toml::Table> = vec![doc];
    if let Some(toml::Value::Table(targets)) = doc.get("target") {
        holders.extend(targets.values().filter_map(toml::Value::as_table));
    }
    let mut out: Vec<&toml::Table> = Vec::new();
    for h in holders {
        out.extend(kinds.iter().filter_map(|k| h.get(*k)?.as_table()));
    }
    if let Some(t) = doc
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
        .and_then(toml::Value::as_table)
    {
        out.push(t);
    }
    out
}

/// A dependency is bound to this checkout by a `path`, or (in a member) by `workspace = true`, which the root's `[workspace.dependencies]` entry binds in turn.
fn deps(doc: &toml::Table) -> Vec<Dep> {
    let mut out = Vec::new();
    for table in dep_tables(doc) {
        for (key, v) in table {
            let krate = v
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(key)
                .to_string();
            let local = v.get("path").is_some()
                || v.get("workspace").and_then(toml::Value::as_bool) == Some(true);
            out.push(Dep { krate, local });
        }
    }
    out
}

fn package_name(doc: &toml::Table) -> Option<String> {
    doc.get("package")?
        .get("name")?
        .as_str()
        .map(str::to_string)
}

fn read(path: &Path, rel: &str) -> Result<toml::Table, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{rel}: {e}"))?;
    text.parse().map_err(|e| format!("{rel}: {e}"))
}

/// The findings of one checkout of the repo `repo`: one line each.
///
/// # Errors
/// The path of a file that cannot be read or parsed (no answer is no pass).
pub fn findings(data: &Data, repo: &str, dir: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let Some(me) = data.get(repo) else {
        return Ok(vec![format!(
            "{repo}: not in the repo list (data/repo-graph.toml): the list is the one place of the new repos"
        )]);
    };
    let mut paths = Vec::new();
    files(dir, &mut paths);
    paths.sort();
    let mut manifests = Vec::new();
    let mut locks = Vec::new();
    for path in &paths {
        let rel = path.strip_prefix(dir).unwrap_or(path).display().to_string();
        let doc = read(path, &rel)?;
        if rel.ends_with("Cargo.lock") {
            locks.push((rel, doc));
        } else {
            manifests.push((rel, doc));
        }
    }
    let own: BTreeSet<String> = manifests
        .iter()
        .filter_map(|(_, d)| package_name(d))
        .collect();
    for (rel, doc) in &manifests {
        for d in deps(doc) {
            judge_dep(data, me, &own, rel, &d, &mut out);
        }
    }
    for (rel, doc) in &locks {
        let packages = doc
            .get("package")
            .and_then(toml::Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        for p in packages {
            let name = p.get("name").and_then(toml::Value::as_str).unwrap_or("");
            if own.contains(name) && p.get("source").is_some() {
                out.push(format!(
                    "{rel}: {name} is a crate of this workspace and the lock holds it a second time from a source (a circle through the registry)"
                ));
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn judge_dep(
    data: &Data,
    me: &super::data::Repo,
    own: &BTreeSet<String>,
    rel: &str,
    d: &Dep,
    out: &mut Vec<String>,
) {
    if own.contains(&d.krate) && !d.local {
        out.push(format!(
            "{rel}: {} is a crate of this workspace but is named without a path (it would be fetched a second time through the registry)",
            d.krate
        ));
    }
    match data.owner(&d.krate) {
        None if data.judges(&d.krate) => out.push(format!(
            "{rel}: {} has a name of the new family but no repo of the list owns it",
            d.krate
        )),
        Some(to) if !data.may_use(me, to) => out.push(format!(
            "{rel}: {} ({}, layer {}) is not usable from {} (layer {}){}",
            d.krate,
            to.name,
            to.layer,
            me.name,
            me.layer,
            if me.only.is_some() {
                ": this repo uses the listed repos only"
            } else {
                ": a repo uses a strictly lower layer only"
            }
        )),
        _ => {}
    }
}
