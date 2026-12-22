//! Pattern: Adapter (the import list `data/crate-import.toml`: written from the old index by a tool run, read back by the generator; the file is
//! data, the first line names the old-index commit it was made from, so a second run on that commit gives byte-equal output).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::import::ImportRow;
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

/// The text of `data/crate-import.toml`: the first line names the old-index commit, then one `[[import]]` per version, sorted.
#[must_use]
pub fn render_import_file(source_commit: &str, rows: &[ImportRow]) -> String {
    let mut sorted: Vec<&ImportRow> = rows.iter().collect();
    sorted.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    let mut out = format!("# source: fs-crates commit {source_commit}\n");
    for r in sorted {
        let _ = write!(
            out,
            "\n[[import]]\nname = \"{}\"\nversion = \"{}\"\nsha256 = \"{}\"\n",
            r.name, r.version, r.sha256
        );
    }
    out
}

/// Read `data/crate-import.toml`: the commit of the first line and the entries.
///
/// # Errors
/// The first line does not name a commit, an entry is malformed, or a `(name, version)` stands twice.
pub fn parse_import_file(text: &str) -> Result<(String, Vec<ImportRow>), String> {
    let commit = text
        .lines()
        .next()
        .and_then(|l| l.strip_prefix("# source: fs-crates commit "))
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .ok_or("the first line must be `# source: fs-crates commit <sha>`")?
        .to_string();
    if commit.len() != 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("the commit on the first line must be 40 hex digits".into());
    }
    let value: toml::Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut rows = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for entry in value
        .get("import")
        .and_then(toml::Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let field = |k: &str| {
            entry
                .get(k)
                .and_then(toml::Value::as_str)
                .map(str::to_string)
                .ok_or(format!("an import entry has no {k}"))
        };
        let row = ImportRow {
            name: field("name")?,
            version: field("version")?,
            sha256: field("sha256")?,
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
) -> Result<Vec<(String, String, String)>, String> {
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
                out.push((
                    row.name,
                    row.vers,
                    format!("yanked in fs-crates at {source_commit}"),
                ));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The text of `data/crate-yanks.toml`: the first line names the old-index commit, then one `[[yank]]` per yanked version, sorted.
#[must_use]
pub fn render_yanks_file(source_commit: &str, yanks: &[(String, String, String)]) -> String {
    let mut sorted: Vec<&(String, String, String)> = yanks.iter().collect();
    sorted.sort();
    let mut out = format!("# source: fs-crates commit {source_commit}\n");
    for (name, version, reason) in sorted {
        let _ = write!(
            out,
            "\n[[yank]]\nname = \"{name}\"\nversion = \"{version}\"\nreason = \"{reason}\"\n"
        );
    }
    out
}

/// Read `data/crate-yanks.toml` as `(name, version, reason)` lines.
///
/// # Errors
/// The file is not valid TOML or an entry lacks a field.
pub fn parse_yanks_file(text: &str) -> Result<Vec<(String, String, String)>, String> {
    let value: toml::Value = text.parse().map_err(|e| format!("not valid TOML: {e}"))?;
    let mut out = Vec::new();
    for entry in value
        .get("yank")
        .and_then(toml::Value::as_array)
        .map_or(&[][..], Vec::as_slice)
    {
        let field = |k: &str| {
            entry
                .get(k)
                .and_then(toml::Value::as_str)
                .map(str::to_string)
                .ok_or(format!("a yank entry has no {k}"))
        };
        out.push((field("name")?, field("version")?, field("reason")?));
    }
    Ok(out)
}
