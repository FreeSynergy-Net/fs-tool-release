//! Pattern: Adapter (the import list `data/crate-import.toml` and the yank list `data/crate-yanks.toml`: written from the old index by a tool
//! run, read back by the generator; both are data, the first line names the 40-hex old-index commit they were made from, so a second run on that
//! commit gives byte-equal files). The TOML text is made by the `toml` serializer, never by `format!`.

use std::collections::{BTreeMap, BTreeSet};

use toml::{map::Map, Value};

use crate::import::ImportRow;
use crate::release::ListedVersion;

/// A read yank file: the old-index commit and its lines.
pub type YankFile = (String, Vec<ListedVersion>);
use crate::row::Row;

/// The import list of an old index folder (path -> content): one entry per version line, the checksum the old index holds.
///
/// # Errors
/// A line is not a version line, or the same `(name, version)` stands twice.
pub fn import_list_from_index(index: &BTreeMap<String, String>) -> Result<Vec<ImportRow>, String> {
    let mut rows: BTreeMap<(String, String), String> = BTreeMap::new();
    for (path, text) in index {
        if path == "config.json" {
            continue;
        }
        for (n, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let row = Row::from_line(line)
                .ok_or_else(|| format!("{path} line {}: not a version line", n + 1))?;
            if rows
                .insert((row.name.clone(), row.vers.clone()), row.cksum)
                .is_some()
            {
                return Err(format!(
                    "{path} line {}: {} {} twice",
                    n + 1,
                    row.name,
                    row.vers
                ));
            }
        }
    }
    Ok(rows
        .into_iter()
        .map(|((name, version), sha256)| ImportRow {
            name,
            version,
            sha256,
        })
        .collect())
}

/// The first line of a data file: `# source: fs-crates commit <40 hex>`; returns the commit.
///
/// # Errors
/// The first line does not name a commit of 40 lowercase hex digits.
pub(crate) fn commit_of(text: &str) -> Result<String, String> {
    let commit = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("# source: fs-crates commit "))
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .ok_or("the first line must be `# source: fs-crates commit <sha>`")?
        .to_string();
    if commit.len() != 40
        || !commit
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err("the commit on the first line must be 40 lowercase hex digits".into());
    }
    Ok(commit)
}

pub(crate) fn table(pairs: &[(&str, &str)]) -> Value {
    Value::Table(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), Value::String((*v).to_string())))
            .collect::<Map<String, Value>>(),
    )
}

fn file_text(commit: &str, key: &str, entries: Vec<Value>) -> Result<String, String> {
    let mut root = Map::new();
    root.insert(key.to_string(), Value::Array(entries));
    let body = toml::to_string(&Value::Table(root))
        .map_err(|e| format!("the TOML could not be written: {e}"))?;
    Ok(format!("# source: fs-crates commit {commit}\n\n{body}"))
}

/// The text of `data/crate-import.toml`: the first line names the old-index commit, then one `[[import]]` per version, sorted.
///
/// # Errors
/// The serializer failed (never a silent header-only file).
pub fn render_import_file(source_commit: &str, rows: &[ImportRow]) -> Result<String, String> {
    let mut sorted: Vec<&ImportRow> = rows.iter().collect();
    sorted.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    let entries = sorted
        .iter()
        .map(|r| {
            table(&[
                ("name", &r.name),
                ("version", &r.version),
                ("sha256", &r.sha256),
            ])
        })
        .collect();
    file_text(source_commit, "import", entries)
}

pub(crate) fn field(entry: &Value, k: &str) -> Result<String, String> {
    entry
        .get(k)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or(format!("an entry has no {k}"))
}

/// Read `data/crate-import.toml`: the commit of the first line and the entries.
///
/// # Errors
/// The first line does not name a 40-hex commit, an entry is malformed, or a `(name, version)` stands twice.
pub fn parse_import_file(text: &str) -> Result<(String, Vec<ImportRow>), String> {
    let commit = commit_of(text)?;
    let value: Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in value
        .get("import")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let row = ImportRow {
            name: field(entry, "name")?,
            version: field(entry, "version")?,
            sha256: field(entry, "sha256")?,
        };
        if !seen.insert((row.name.clone(), row.version.clone())) {
            return Err(format!("{} {} twice", row.name, row.version));
        }
        rows.push(row);
    }
    Ok((commit, rows))
}

/// The yank lines the old index holds (`yanked: true`), as `(name, version, reason)` for the yank list: the yank state of the old index is
/// data from the first run on, so the import never un-yanks a version.
///
/// # Errors
/// A line is not a version line.
pub fn yanks_from_index(
    index: &BTreeMap<String, String>,
    source_commit: &str,
) -> Result<Vec<ListedVersion>, String> {
    let mut out = Vec::new();
    for (path, text) in index {
        if path == "config.json" {
            continue;
        }
        for (n, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let row = Row::from_line(line)
                .ok_or_else(|| format!("{path} line {}: not a version line", n + 1))?;
            if row.yanked {
                out.push(ListedVersion {
                    name: row.name,
                    version: row.vers,
                    reason: format!("yanked in fs-crates at {source_commit}"),
                });
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The text of `data/crate-yanks.toml`: the first line names the old-index commit, then one `[[yank]]` per yanked version, sorted.
///
/// # Errors
/// The serializer failed (never a silent header-only file).
pub fn render_yanks_file(source_commit: &str, yanks: &[ListedVersion]) -> Result<String, String> {
    let mut sorted: Vec<&ListedVersion> = yanks.iter().collect();
    sorted.sort();
    let entries = sorted
        .iter()
        .map(|y| {
            table(&[
                ("name", &y.name),
                ("version", &y.version),
                ("reason", &y.reason),
            ])
        })
        .collect();
    file_text(source_commit, "yank", entries)
}

/// Read `data/crate-yanks.toml`: the commit of the first line and the `(name, version, reason)` lines.
///
/// # Errors
/// The first line does not name a 40-hex commit, the file is not valid TOML, an entry lacks a field, or a `(name, version)` stands twice.
pub fn parse_yanks_file(text: &str) -> Result<YankFile, String> {
    let commit = commit_of(text)?;
    let value: Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in value
        .get("yank")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let line = ListedVersion {
            name: field(entry, "name")?,
            version: field(entry, "version")?,
            reason: field(entry, "reason")?,
        };
        if !seen.insert((line.name.clone(), line.version.clone())) {
            return Err(format!("{} {} twice", line.name, line.version));
        }
        out.push(line);
    }
    Ok((commit, out))
}

/// The rows of an index (the folder read by `read_index_dir`) keyed by name and version: the `previous` map of a run (a deployed row never
/// changes).
///
/// # Errors
/// A line that is not a version line, or the same version twice.
pub fn rows_of_index(
    index: &BTreeMap<String, String>,
) -> Result<BTreeMap<(String, String), Row>, String> {
    let mut rows = BTreeMap::new();
    for (path, text) in index {
        if path == "config.json" {
            continue;
        }
        for (n, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let row = Row::from_line(line)
                .ok_or_else(|| format!("{path} line {}: not a version line", n + 1))?;
            let key = (row.name.clone(), row.vers.clone());
            if rows.insert(key, row).is_some() {
                return Err(format!("{path} line {}: a version twice", n + 1));
            }
        }
    }
    Ok(rows)
}
