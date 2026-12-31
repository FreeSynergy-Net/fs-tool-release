//! Pattern: Specification – what a conversion head may add to a frozen repo without it being a pin (no I/O; the registry is asked
//! through a trait the step implements).
//!
//! A sheet+natives conversion deletes the old service crate and brings a natives crate: a new `Cargo.toml` and a `Cargo.lock`
//! that grows. That is excused only when the build stays inside what the registry already vouches for: no `[patch]`, no `git`
//! or foreign registry dependency, no path that leaves the repo, no build script, every package of the lock either a member of the
//! repo, a crates.io package with a checksum, or a package of our registry whose checksum equals the registry index.

use std::collections::BTreeMap;

use crate::frozen_repos::FileChange;

/// The source line our registry has in a `Cargo.lock`.
pub const OUR_REGISTRY: &str = "registry+https://github.com/FreeSynergy-Net/fs-crates";
/// The source line the sparse index of the Repository has in a `Cargo.lock` (after the registry switch, R5): the same registry, the new address.
pub const OUR_REGISTRY_SPARSE: &str =
    "sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/";
/// The source line of crates.io in a `Cargo.lock`.
pub const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The registry index seen from the guard: the checksum our registry holds for one crate version.
pub trait RegistryIndex {
    /// `Ok(None)`: the registry has no such version. An error means "cannot tell" and is a refusal.
    ///
    /// # Errors
    /// The text of the failure.
    fn checksum(&self, name: &str, version: &str) -> Result<Option<String>, String>;
}

/// Whether the head stays inside the registry: every changed file that could pin something outside is clean.
///
/// # Errors
/// The path of the file that cannot be judged (it does not parse).
pub fn is_registry_only(changes: &[FileChange], index: &dyn RegistryIndex) -> Result<bool, String> {
    let members = member_names(changes);
    for c in changes {
        let Some(new) = &c.new else { continue };
        let (path, name) = (
            c.path.as_str(),
            c.path.rsplit('/').next().unwrap_or(&c.path),
        );
        if name == "build.rs" {
            return Ok(false);
        }
        if name == "Cargo.toml" {
            let doc: toml::Table = new.parse().map_err(|_| path.to_string())?;
            if !manifest_inside(&doc, path) {
                return Ok(false);
            }
        }
        if name == "Cargo.lock" {
            // a lock below the root is a second workspace: a pin
            if path != "Cargo.lock"
                || !lock_inside(new, &members, index).map_err(|e| format!("{path}: {e}"))?
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// The names a source-less lock package may have: the source-less packages the old lock already had, and the packages of the
/// manifests the head adds or changes whose name is ours (`fs-` prefix). A foreign crate copied in with its own manifest (`serde`)
/// is therefore a pin. Limit: a foreign crate renamed `fs-...` is not seen here; that stays a matter of review.
fn member_names(changes: &[FileChange]) -> Vec<String> {
    let mut names = Vec::new();
    for c in changes {
        let name = c.path.rsplit('/').next().unwrap_or(&c.path);
        if name == "Cargo.toml" {
            if let Some(Ok(doc)) = c.new.as_deref().map(str::parse::<toml::Table>) {
                names.extend(
                    doc.get("package")
                        .and_then(|p| p.get("name"))
                        .and_then(toml::Value::as_str)
                        .filter(|n| n.starts_with("fs-"))
                        .map(str::to_string),
                );
            }
        }
        if name == "Cargo.lock" {
            if let Some(Ok(rows)) = c.old.as_deref().map(lock_rows) {
                names.extend(rows.into_iter().filter(|r| r.2.is_empty()).map(|r| r.0));
            }
        }
    }
    names
}

/// A manifest with no `[patch]`, no `[replace]`, no `build`, no `git` and no foreign registry dependency, and no `path` that leaves
/// the repo (checked on every `path` value of the file: dependencies, `[lib]`, `[[bin]]`, workspace members).
fn manifest_inside(doc: &toml::Table, manifest_path: &str) -> bool {
    if doc.contains_key("patch") || doc.contains_key("replace") {
        return false;
    }
    if doc.get("package").and_then(|p| p.get("build")).is_some() {
        return false;
    }
    let dir = manifest_path.rsplit_once('/').map_or("", |(d, _)| d);
    value_inside(&toml::Value::Table(doc.clone()), dir)
}

fn value_inside(v: &toml::Value, dir: &str) -> bool {
    match v {
        toml::Value::Table(t) => t.iter().all(|(k, v)| match (k.as_str(), v) {
            ("git" | "registry-index", _) => false,
            // our own registry is named `freesynergy` in every manifest of ours; any other registry is a pin
            ("registry", v) => v.as_str() == Some("freesynergy"),
            ("path", toml::Value::String(p)) => stays_inside(dir, p),
            _ => value_inside(v, dir),
        }),
        toml::Value::Array(a) => a.iter().all(|v| value_inside(v, dir)),
        _ => true,
    }
}

/// Whether `rel`, joined to the folder `dir` of the repo, stays under the repo root.
fn stays_inside(dir: &str, rel: &str) -> bool {
    if rel.starts_with('/') || rel.contains(':') || rel.contains('\\') {
        return false;
    }
    let mut depth =
        i32::try_from(dir.split('/').filter(|p| !p.is_empty()).count()).unwrap_or(i32::MAX);
    for part in rel.split('/') {
        match part {
            "" | "." => {}
            ".." => depth -= 1,
            _ => depth += 1,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

/// `(version, source, checksum)` per package name of a lock text.
fn lock_rows(text: &str) -> Result<Vec<(String, String, String, String)>, String> {
    let doc: toml::Table = text.parse().map_err(|_| "does not parse".to_string())?;
    let Some(toml::Value::Array(pkgs)) = doc.get("package") else {
        return Ok(Vec::new());
    };
    let field = |p: &toml::Value, k: &str| {
        p.get(k)
            .and_then(toml::Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    Ok(pkgs
        .iter()
        .map(|p| {
            (
                field(p, "name"),
                field(p, "version"),
                field(p, "source"),
                field(p, "checksum"),
            )
        })
        .collect())
}

/// Every package of the lock is a member (no source), a crates.io package with a checksum, or our registry's package with the
/// checksum the index holds. Anything else (git, another registry, a missing checksum, a version the index does not know) is no.
fn lock_inside(text: &str, members: &[String], index: &dyn RegistryIndex) -> Result<bool, String> {
    let mut known: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    for (name, version, source, checksum) in lock_rows(text)? {
        let ok = match source.as_str() {
            "" => members.contains(&name),
            CRATES_IO => !checksum.is_empty(),
            OUR_REGISTRY | OUR_REGISTRY_SPARSE => {
                let key = (name.clone(), version.clone());
                if !known.contains_key(&key) {
                    known.insert(key.clone(), index.checksum(&name, &version)?);
                }
                known[&key].as_deref() == Some(checksum.as_str()) && !checksum.is_empty()
            }
            _ => false,
        };
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The packages `(name, version, source)` of a `Cargo.lock` text; `None` when it does not parse.
fn lock_packages(text: &str) -> Option<Vec<(String, String, String)>> {
    let doc: toml::Table = text.parse().ok()?;
    let Some(toml::Value::Array(pkgs)) = doc.get("package") else {
        return Some(Vec::new());
    };
    let field = |p: &toml::Value, k: &str| {
        p.get(k)
            .and_then(toml::Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    Some(
        pkgs.iter()
            .map(|p| (field(p, "name"), field(p, "version"), field(p, "source")))
            .collect(),
    )
}

/// A lock change is excused only when the lock shrinks: every package of the new lock is in the old one with the same version
/// and source (nothing added, nothing bumped).
pub(crate) fn lock_only_shrinks(old: &str, new: &str) -> Option<bool> {
    let (old, new) = (lock_packages(old)?, lock_packages(new)?);
    Some(new.iter().all(|p| old.contains(p)))
}
