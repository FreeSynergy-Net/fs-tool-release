//! Pattern: Adapter + Specification (the expected-additions list `data/expected-additions.toml`, ONE file with two kinds of entry: `old-index` (proven
//! against the old index at its own commit, see `extra_file`) and `attested` (a version the generator makes from a release, expected as a generated-only
//! row of the nightly compare, and only with exactly its tag and commit).
//!
//! Header: line 1 `# source: fs-crates commit <the commit of crate-import.toml>`, line 2 `# freeze: fs-crates commit <the freeze point>`.

use std::collections::{BTreeMap, BTreeSet};

use toml::Value;

use crate::extra_file::{header_commit, lower_hex, shape, ExtraRow, OldIndexHistory};
use crate::generate::Report;
use crate::import::ImportRow;
use crate::import_file::{field, table};
use crate::release::Release;

/// One version that the generator makes from an attested release and that the old index does not hold: it is expected as a generated-only row of
/// the nightly compare, and only with exactly this tag and this commit.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AttestedRow {
    /// Crate name.
    pub name: String,
    /// Version.
    pub version: String,
    /// The checksum of the `.crate` file of the release (64 lowercase hex).
    pub sha256: String,
    /// The repository the release came from, `<owner>/<name>`.
    pub repo: String,
    /// The tag of the release (`v<version>`).
    pub tag: String,
    /// The commit the tag points to (40 lowercase hex).
    pub sha: String,
}

/// The whole expected-additions file: the two header commits and both kinds of entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Additions {
    /// The commit of the import file this file extends.
    pub source: String,
    /// The freeze point of the old index.
    pub freeze: String,
    /// Versions taken from the old index at their own commit (kind `old-index`).
    pub old_index: Vec<ExtraRow>,
    /// Versions generated from an attested release (kind `attested`).
    pub attested: Vec<AttestedRow>,
}

fn attested_shape(row: &AttestedRow) -> Result<(), String> {
    let plain = |t: &str| {
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            && !t.starts_with(['-', '.'])
    };
    let repo_ok = row
        .repo
        .split_once('/')
        .is_some_and(|(owner, name)| plain(owner) && plain(name));
    let problem = if !plain_crate_name(&row.name) {
        "the name"
    } else if semver::Version::parse(&row.version).is_err() {
        "the version"
    } else if !lower_hex(&row.sha256, 64) {
        "the checksum (64 lowercase hex)"
    } else if !repo_ok {
        "the repository (<owner>/<name>)"
    } else if row.tag != format!("v{}", row.version) {
        "the tag (v<version>)"
    } else if !lower_hex(&row.sha, 40) {
        "the commit (40 lowercase hex)"
    } else {
        return Ok(());
    };
    Err(format!("wrong shape: {problem}"))
}

fn plain_crate_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// The text of the expected-additions file: both header lines, then one `[[addition]]` per entry, sorted by crate and version.
///
/// # Errors
/// The serializer failed.
pub fn render_additions_file(additions: &Additions) -> Result<String, String> {
    let mut entries: Vec<((String, String), Value)> = Vec::new();
    for r in &additions.old_index {
        entries.push((
            (r.name.clone(), r.version.clone()),
            table(&[
                ("crate", &r.name),
                ("version", &r.version),
                ("cksum", &r.sha256),
                ("kind", "old-index"),
                ("index_commit", &r.index_commit),
                ("reason", &r.reason),
            ]),
        ));
    }
    for r in &additions.attested {
        entries.push((
            (r.name.clone(), r.version.clone()),
            table(&[
                ("crate", &r.name),
                ("version", &r.version),
                ("cksum", &r.sha256),
                ("kind", "attested"),
                ("repo", &r.repo),
                ("tag", &r.tag),
                ("sha", &r.sha),
            ]),
        ));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut root = toml::map::Map::new();
    root.insert(
        "addition".into(),
        Value::Array(entries.into_iter().map(|(_, v)| v).collect()),
    );
    let body = toml::to_string(&Value::Table(root))
        .map_err(|e| format!("the TOML could not be written: {e}"))?;
    Ok(format!(
        "# source: fs-crates commit {}\n# freeze: fs-crates commit {}\n\n{body}",
        additions.source, additions.freeze
    ))
}

const OLD_KEYS: [&str; 6] = [
    "crate",
    "version",
    "cksum",
    "kind",
    "index_commit",
    "reason",
];
const ATTESTED_KEYS: [&str; 7] = ["crate", "version", "cksum", "kind", "repo", "tag", "sha"];

fn exact_keys(entry: &Value, allowed: &[&str]) -> Result<(), String> {
    let table = entry.as_table().ok_or("an entry is not a table")?;
    match table.keys().find(|k| !allowed.contains(&k.as_str())) {
        Some(key) => Err(format!(
            "an entry has the key {key}, which its kind does not have"
        )),
        None => Ok(()),
    }
}

/// Reads the expected-additions file.
///
/// # Errors
/// A header line is missing or is not a 40 lowercase hex commit, an entry lacks a field or has one its kind does not have, the kind is unknown, a
/// `(crate, version)` stands twice (also across the two kinds), or the entries are not in sorted order (the order is part of the file, so a second run
/// gives the same bytes).
pub fn parse_additions_file(text: &str) -> Result<Additions, String> {
    let mut out = Additions {
        source: header_commit(text, 0, "source")?,
        freeze: header_commit(text, 1, "freeze")?,
        ..Additions::default()
    };
    let value: Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut seen = BTreeSet::new();
    let mut last: Option<(String, String)> = None;
    for entry in value
        .get("addition")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let (name, version, sha256) = (
            field(entry, "crate")?,
            field(entry, "version")?,
            field(entry, "cksum")?,
        );
        let key = (name.clone(), version.clone());
        let label = format!("{name} {version}");
        match field(entry, "kind")?.as_str() {
            "old-index" => {
                exact_keys(entry, &OLD_KEYS).map_err(|why| format!("{label}: {why}"))?;
                let row = ExtraRow {
                    name,
                    version,
                    sha256,
                    index_commit: field(entry, "index_commit")?,
                    reason: field(entry, "reason")?,
                };
                shape(&row).map_err(|why| format!("{label}: {why}"))?;
                out.old_index.push(row);
            }
            "attested" => {
                exact_keys(entry, &ATTESTED_KEYS).map_err(|why| format!("{label}: {why}"))?;
                let row = AttestedRow {
                    name,
                    version,
                    sha256,
                    repo: field(entry, "repo")?,
                    tag: field(entry, "tag")?,
                    sha: field(entry, "sha")?,
                };
                attested_shape(&row).map_err(|why| format!("{label}: {why}"))?;
                out.attested.push(row);
            }
            other => return Err(format!("{label}: the kind {other:?} is not known")),
        }
        if !seen.insert(key.clone()) {
            return Err(format!("{label} twice"));
        }
        if last.as_ref().is_some_and(|before| before > &key) {
            return Err(format!(
                "{label}: the entries must be sorted by crate and version"
            ));
        }
        last = Some(key);
    }
    Ok(out)
}

/// Proves every attested entry against what the old index and the import list hold: an entry is refused when it is also in the import list or when
/// the old index already holds the version at the freeze point (such a version is never expected as an addition: it is a row of the reference).
/// All refusals are collected.
///
/// # Errors
/// The refusals, by `(name, version)`.
pub fn check_attested(
    rows: &[AttestedRow],
    freeze: &str,
    imports: &[ImportRow],
    history: &dyn OldIndexHistory,
) -> Result<(), BTreeMap<(String, String), String>> {
    let mut refused = BTreeMap::new();
    for row in rows {
        let why = if imports
            .iter()
            .any(|i| i.name == row.name && i.version == row.version)
        {
            Some("also in the import list (one source only)".to_owned())
        } else {
            match history.cksum_at(freeze, &row.name, &row.version) {
                Ok(None) => None,
                Ok(Some(_)) => Some(format!(
                    "the old index already holds this version at {freeze}: it can never be an attested addition"
                )),
                Err(why) => Some(why),
            }
        };
        if let Some(why) = why {
            refused.insert((row.name.clone(), row.version.clone()), why);
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        Err(refused)
    }
}

/// Proves that every attested entry was PRODUCED by the generator from exactly the release it names: a row of the attested report with this checksum
/// exists, and a collected release of exactly this repository, tag and tag commit holds an asset of this crate, version and checksum. A name alone never
/// accepts a row; an entry that was not produced is refused (the list is not a wish list). All refusals are collected.
///
/// # Errors
/// The refusals, by `(name, version)`.
pub fn check_attested_origin(
    rows: &[AttestedRow],
    releases: &[Release],
    attested: &Report,
) -> Result<(), BTreeMap<(String, String), String>> {
    let mut refused = BTreeMap::new();
    for row in rows {
        let produced = attested.rows.get(&row.name).is_some_and(|list| {
            list.iter()
                .any(|r| r.vers == row.version && r.cksum == row.sha256)
        });
        let from_there = releases.iter().any(|rel| {
            rel.repo.slug == row.repo
                && rel.tag == row.tag
                && rel.tag_commit == row.sha
                && rel.assets.iter().any(|a| {
                    a.name == row.name && a.version == row.version && a.sha256 == row.sha256
                })
        });
        let why = match (produced, from_there) {
            (true, true) => continue,
            (false, _) => "no row was generated for it with this checksum",
            (true, false) => {
                "the generated row did not come from exactly this repository, tag and commit"
            }
        };
        refused.insert((row.name.clone(), row.version.clone()), why.to_owned());
    }
    if refused.is_empty() {
        Ok(())
    } else {
        Err(refused)
    }
}
