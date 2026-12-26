//! Pattern: Adapter + Specification (the extra import list `data/crate-import-extra.toml`: the few old versions that the freeze-point refresh
//! would add but that are NOT attested, as named data rows; each row is proven against the old index at ITS OWN commit, and the proven rows are
//! handed to the import path as plain `ImportRow`s, so the `.crate` bytes are recomputed there and the combine rule (imported AND attested is
//! red) covers them without a second code path).
//!
//! Header: line 1 `# source: fs-crates commit <the commit of crate-import.toml>`, line 2 `# freeze: fs-crates commit <the freeze point>`.
//! The file lives in the same commit as the import data it extends and is deleted with the R5 switch (count 0). Fails closed: a row that cannot be
//! proven, for any reason, is refused and the run is red.

use std::collections::{BTreeMap, BTreeSet};

use toml::Value;

use crate::import::ImportRow;
use crate::import_file::{field, table};

/// One extra version, named with everything the proof needs.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExtraRow {
    /// Crate name.
    pub name: String,
    /// Version.
    pub version: String,
    /// The checksum the old index holds for it.
    pub sha256: String,
    /// The old-index commit that holds the version line.
    pub index_commit: String,
    /// Why this version is not generated from an attestation (read by a person).
    pub reason: String,
}

/// What the proof needs from the history of the old index (a git checkout in a run, a map in a test).
pub trait OldIndexHistory {
    /// The checksum of `(name, version)` in the old index AT `commit`, or `None` when that commit has no such line.
    ///
    /// # Errors
    /// The index could not be read (the run is red; nothing is guessed).
    fn cksum_at(&self, commit: &str, name: &str, version: &str) -> Result<Option<String>, String>;

    /// Whether `ancestor` is an ancestor of `descendant` (a commit is its own ancestor).
    ///
    /// # Errors
    /// The index could not be read.
    fn is_ancestor(&self, ancestor: &str, descendant: &str) -> Result<bool, String>;
}

fn lower_hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The shape every field must have BEFORE it is used for anything (a git call builds `<commit>:<path>` from these): commits are 40 LOWERCASE hex (so a
/// commit has ONE spelling and a string compare means the commit), the checksum is 64 lowercase hex, the name is a plain lowercase crate name that
/// starts with a letter or digit, the version is a semver version, and the reason is not empty.
fn shape(row: &ExtraRow) -> Result<(), String> {
    let plain_name = row
        .name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && row
            .name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    let problem = if !plain_name {
        "the name"
    } else if semver::Version::parse(&row.version).is_err() {
        "the version"
    } else if !lower_hex(&row.sha256, 64) {
        "the checksum (64 lowercase hex)"
    } else if !lower_hex(&row.index_commit, 40) {
        "the index commit (40 lowercase hex)"
    } else if row.reason.trim().is_empty() {
        "the reason (empty)"
    } else {
        return Ok(());
    };
    Err(format!("wrong shape: {problem}"))
}

fn header_commit(text: &str, line: usize, word: &str) -> Result<String, String> {
    let wanted = format!("# {word}: fs-crates commit ");
    let commit = text
        .lines()
        .nth(line)
        .and_then(|l| l.strip_prefix(wanted.as_str()))
        .map(str::trim)
        .ok_or_else(|| format!("line {} must be `{wanted}<40 lowercase hex>`", line + 1))?;
    if lower_hex(commit, 40) {
        Ok(commit.to_owned())
    } else {
        Err(format!(
            "line {}: the commit must be 40 lowercase hex digits",
            line + 1
        ))
    }
}

/// The text of the extra file: both header lines, then one `[[extra]]` per row, sorted by name and version.
///
/// # Errors
/// The serializer failed.
pub fn render_extra_file(source: &str, freeze: &str, rows: &[ExtraRow]) -> Result<String, String> {
    let mut sorted: Vec<&ExtraRow> = rows.iter().collect();
    sorted.sort();
    let entries = sorted
        .iter()
        .map(|r| {
            table(&[
                ("name", &r.name),
                ("version", &r.version),
                ("sha256", &r.sha256),
                ("index_commit", &r.index_commit),
                ("reason", &r.reason),
            ])
        })
        .collect();
    let mut root = toml::map::Map::new();
    root.insert("extra".into(), Value::Array(entries));
    let body = toml::to_string(&Value::Table(root))
        .map_err(|e| format!("the TOML could not be written: {e}"))?;
    Ok(format!(
        "# source: fs-crates commit {source}\n# freeze: fs-crates commit {freeze}\n\n{body}"
    ))
}

/// Reads the extra file: `(source commit, freeze commit, rows)`.
///
/// # Errors
/// A header line is missing or is not a 40 lowercase hex commit, an entry lacks a field, a `(name, version)` stands twice, or the entries are not in sorted order
/// (the order is part of the file, so a second run gives the same bytes).
pub fn parse_extra_file(text: &str) -> Result<(String, String, Vec<ExtraRow>), String> {
    let source = header_commit(text, 0, "source")?;
    let freeze = header_commit(text, 1, "freeze")?;
    let value: Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut rows: Vec<ExtraRow> = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in value
        .get("extra")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let row = ExtraRow {
            name: field(entry, "name")?,
            version: field(entry, "version")?,
            sha256: field(entry, "sha256")?,
            index_commit: field(entry, "index_commit")?,
            reason: field(entry, "reason")?,
        };
        shape(&row).map_err(|why| format!("{} {}: {why}", row.name, row.version))?;
        if !seen.insert((row.name.clone(), row.version.clone())) {
            return Err(format!("{} {} twice", row.name, row.version));
        }
        if rows.last().is_some_and(|before| before > &row) {
            return Err(format!(
                "{} {}: the entries must be sorted by name and version",
                row.name, row.version
            ));
        }
        rows.push(row);
    }
    Ok((source, freeze, rows))
}

/// Proves every row against the old index; the proven rows come back as import rows. All refusals are collected (nothing is hidden behind the first).
///
/// A row is refused when it stands twice, is also in the import list, names a commit that is not strictly after `source` and at or before `freeze`,
/// or when the old index does not hold exactly this version with exactly this checksum at that commit (or cannot be read).
///
/// # Errors
/// The refusals, by `(name, version)`.
pub fn check_extra(
    rows: &[ExtraRow],
    source: &str,
    freeze: &str,
    imports: &[ImportRow],
    history: &dyn OldIndexHistory,
) -> Result<Vec<ImportRow>, BTreeMap<(String, String), String>> {
    let mut refused: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for row in rows {
        let key = (row.name.clone(), row.version.clone());
        match prove(row, source, freeze, imports, history) {
            _ if !seen.insert(key.clone()) => {
                refused.insert(key, "listed twice in the extra list".into());
            }
            Ok(()) => out.push(ImportRow {
                name: row.name.clone(),
                version: row.version.clone(),
                sha256: row.sha256.clone(),
            }),
            Err(why) => {
                refused.insert(key, why);
            }
        }
    }
    if refused.is_empty() {
        Ok(out)
    } else {
        Err(refused)
    }
}

fn prove(
    row: &ExtraRow,
    source: &str,
    freeze: &str,
    imports: &[ImportRow],
    history: &dyn OldIndexHistory,
) -> Result<(), String> {
    shape(row)?;
    if !lower_hex(source, 40) || !lower_hex(freeze, 40) {
        return Err(
            "wrong shape: the source and the freeze commit must be 40 lowercase hex".into(),
        );
    }
    if imports
        .iter()
        .any(|i| i.name == row.name && i.version == row.version)
    {
        return Err("also in the import list (one source only)".into());
    }
    let after_source =
        row.index_commit != source && history.is_ancestor(source, &row.index_commit)?;
    if !after_source || !history.is_ancestor(&row.index_commit, freeze)? {
        return Err(format!(
            "the index commit {} is not between {source} (exclusive) and {freeze}",
            row.index_commit
        ));
    }
    match history.cksum_at(&row.index_commit, &row.name, &row.version)? {
        None => Err(format!("not in the old index at {}", row.index_commit)),
        Some(held) if held != row.sha256 => Err(format!(
            "the old index holds checksum {held} at {}, not the listed one",
            row.index_commit
        )),
        Some(_) => Ok(()),
    }
}
