//! Pattern: Adapter (the packaged `Cargo.toml` of a `.crate` read into an index row; the `.crate` format is Cargo's, not ours).

use std::collections::BTreeMap;
use std::io::Read;

use sha2::{Digest, Sha256};
use toml::Value;

use crate::row::{Dep, Row};

/// The lower-case hex sha256 of `bytes`.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// The row of a `.crate`: identity, dependencies and features come from the crate's own `Cargo.toml`, the checksum is the recomputed sha256 of
/// the bytes. `Err` names why the file cannot be read.
///
/// # Errors
/// The archive is not a gzip tar, holds no `<name>-<version>/Cargo.toml`, or the manifest is not valid.
pub fn row_from_crate(bytes: &[u8]) -> Result<Row, String> {
    row_from_crate_with(bytes, &default_own_registries())
}

/// The registries of OUR index (the old git index and the new sparse address): a dependency that names one of them is written without a
/// `registry`, the way Cargo writes a dependency of the registry the crate is published to.
#[must_use]
pub fn default_own_registries() -> Vec<String> {
    vec![
        "https://github.com/FreeSynergy-Net/fs-crates".to_string(),
        "sparse+https://repository.freesynergy.net/crates/".to_string(),
    ]
}

/// As [`row_from_crate`], with the registries that count as ours given.
///
/// # Errors
/// As [`row_from_crate`].
pub fn row_from_crate_with(bytes: &[u8], own: &[String]) -> Result<Row, String> {
    let (top, manifest) = read_manifest(bytes)?;
    let package = manifest.get("package").ok_or("no [package] table")?;
    let text = |k: &str| package.get(k).and_then(Value::as_str).map(str::to_string);
    let name = text("name").ok_or("no package name")?;
    let vers = text("version").ok_or("no package version")?;
    if top != format!("{name}-{vers}") {
        return Err(format!(
            "the manifest sits in {top}/, not in {name}-{vers}/"
        ));
    }
    let mut row = Row::new(&name, &vers, &sha256_hex(bytes));
    row.rust_version = text("rust-version");
    row.links = text("links");
    collect_deps(&manifest, &mut row)?;
    split_features(&manifest, &mut row);
    for dep in &mut row.deps {
        if dep
            .registry
            .as_ref()
            .is_some_and(|r| own.iter().any(|o| same_registry(o, r)))
        {
            dep.registry = None;
        }
    }
    Ok(row)
}

/// The index URL Cargo writes for a dependency from crates.io: the packaged manifest names NO `registry-index` for it, and names ours for a
/// dependency of our own registry (measured on the 1,823 rows of the old index, 23.12.2026; the plan assumed the opposite).
pub(crate) const CRATES_IO: &str = "https://github.com/rust-lang/crates.io-index";

/// Whether two registry URLs name the same index: case, a trailing slash and a `.git` suffix do not count (N9).
#[must_use]
pub fn same_registry(a: &str, b: &str) -> bool {
    fn norm(u: &str) -> String {
        let u = u.trim().to_ascii_lowercase();
        let u = u.trim_end_matches('/');
        u.strip_suffix(".git")
            .unwrap_or(u)
            .trim_end_matches('/')
            .to_string()
    }
    norm(a) == norm(b)
}

/// Code floors against a hostile archive (security floors, never weaker): the manifest, the bytes unpacked and the entries walked.
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;

/// The manifest and the top folder it was found in.
fn read_manifest(bytes: &[u8]) -> Result<(String, Value), String> {
    let gz = flate2::read::GzDecoder::new(bytes).take(MAX_UNPACKED_BYTES);
    let mut archive = tar::Archive::new(gz);
    for (walked, entry) in archive
        .entries()
        .map_err(|e| format!("not a tar archive: {e}"))?
        .enumerate()
    {
        if walked >= MAX_ENTRIES {
            return Err(format!("more than {MAX_ENTRIES} entries in the archive"));
        }
        let entry = entry.map_err(|e| {
            format!("bad tar entry (or more than {MAX_UNPACKED_BYTES} bytes unpacked): {e}")
        })?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let parts: Vec<_> = path.components().collect();
        if parts.len() == 2 && path.file_name().is_some_and(|f| f == "Cargo.toml") {
            let top = parts[0].as_os_str().to_string_lossy().into_owned();
            let mut text = String::new();
            let read = entry
                .take(MAX_MANIFEST_BYTES + 1)
                .read_to_string(&mut text)
                .map_err(|e| format!("Cargo.toml unreadable: {e}"))?;
            if read as u64 > MAX_MANIFEST_BYTES {
                return Err(format!(
                    "Cargo.toml is larger than {MAX_MANIFEST_BYTES} bytes"
                ));
            }
            return text
                .parse::<Value>()
                .map(|v| (top, v))
                .map_err(|e| format!("Cargo.toml invalid: {e}"));
        }
    }
    Err("no Cargo.toml at the top of the archive".into())
}

fn collect_deps(manifest: &Value, row: &mut Row) -> Result<(), String> {
    for (table, kind) in [
        ("dependencies", "normal"),
        ("dev-dependencies", "dev"),
        ("build-dependencies", "build"),
    ] {
        add_table(manifest.get(table), kind, None, row)?;
    }
    if let Some(targets) = manifest.get("target").and_then(Value::as_table) {
        for (target, body) in targets {
            for (table, kind) in [
                ("dependencies", "normal"),
                ("dev-dependencies", "dev"),
                ("build-dependencies", "build"),
            ] {
                add_table(body.get(table), kind, Some(target), row)?;
            }
        }
    }
    row.deps.sort_by(|a, b| {
        (&a.name, &a.kind, &a.target, &a.package).cmp(&(&b.name, &b.kind, &b.target, &b.package))
    });
    Ok(())
}

fn add_table(
    table: Option<&Value>,
    kind: &str,
    target: Option<&String>,
    row: &mut Row,
) -> Result<(), String> {
    let Some(table) = table.and_then(Value::as_table) else {
        return Ok(());
    };
    for (key, spec) in table {
        let (version, details) = match spec {
            Value::String(v) => (Some(v.clone()), None),
            Value::Table(t) => (
                t.get("version").and_then(Value::as_str).map(str::to_string),
                Some(t),
            ),
            _ => return Err(format!("dependency {key}: unreadable")),
        };
        let version = version
            .ok_or_else(|| format!("dependency {key}: no version in the packaged manifest"))?;
        let req = semver::VersionReq::parse(&version)
            .map_err(|e| format!("dependency {key}: bad version requirement: {e}"))?
            .to_string();
        let get = |k: &str| details.and_then(|t| t.get(k));
        let features: Vec<String> = get("features")
            .and_then(Value::as_array)
            .map_or_default(|a| {
                a.iter()
                    .filter_map(|f| f.as_str().map(str::to_string))
                    .collect()
            });
        let default_features = get("default-features")
            .or_else(|| get("default_features"))
            .and_then(Value::as_bool)
            .unwrap_or(true);
        row.deps.push(Dep {
            name: key.clone(),
            req,
            features,
            optional: get("optional").and_then(Value::as_bool).unwrap_or(false),
            default_features,
            target: target.cloned(),
            kind: kind.into(),
            registry: Some(
                get("registry-index")
                    .and_then(Value::as_str)
                    .map_or_else(|| CRATES_IO.to_string(), str::to_string),
            ),
            package: get("package").and_then(Value::as_str).map(str::to_string),
        });
    }
    Ok(())
}

fn split_features(manifest: &Value, row: &mut Row) {
    let Some(table) = manifest.get("features").and_then(Value::as_table) else {
        return;
    };
    let mut plain: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut extended: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (feature, list) in table {
        let items: Vec<String> = list.as_array().map_or_default(|a| {
            a.iter()
                .filter_map(|f| f.as_str().map(str::to_string))
                .collect()
        });
        let newer = items
            .iter()
            .any(|i| i.starts_with("dep:") || i.contains("?/"));
        if newer {
            extended.insert(feature.clone(), items)
        } else {
            plain.insert(feature.clone(), items)
        };
    }
    row.features = plain;
    row.features2 = extended;
}
