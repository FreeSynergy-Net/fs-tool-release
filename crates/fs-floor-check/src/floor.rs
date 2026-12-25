//! The floor data file: closed schema, strict reader, and the shrink-never comparison.
//!
//! Pattern: Value Object (a parsed, validated file; no global state).

use semver::Version;
use toml::{Table, Value};

/// One row: the lowest version of a crate without the flaw.
#[derive(Debug, Clone)]
pub struct Row {
    /// The crate name, always one of ours (`fs-` prefix).
    pub krate: String,
    /// The lowest good version (a full release version, never a pre-release).
    pub first_good: Version,
    /// What the flaw allowed, in plain words.
    pub reason: String,
    /// The name of the fix.
    pub advisory: String,
}

/// The whole file.
#[derive(Debug, Clone)]
pub struct Floor {
    /// Who asked for the rows.
    pub changed_by: String,
    /// The rows, in file order.
    pub rows: Vec<Row>,
}

fn text<'a>(table: &'a Table, key: &str, what: &str) -> Result<&'a str, String> {
    match table.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s),
        Some(Value::String(_)) => Err(format!("{what}: the key `{key}` is empty")),
        Some(_) => Err(format!("{what}: the key `{key}` is not a text")),
        None => Err(format!("{what}: the key `{key}` is missing")),
    }
}

fn row(table: &Table, number: usize) -> Result<Row, String> {
    let what = format!("floor row {number}");
    for key in table.keys() {
        if !["crate", "first_good", "reason", "advisory"].contains(&key.as_str()) {
            return Err(format!("{what}: unknown key `{key}`"));
        }
    }
    let krate = text(table, "crate", &what)?;
    if !krate.starts_with("fs-") {
        return Err(format!(
            "{what}: the crate `{krate}` is not one of ours (the name must start with `fs-`); a floor on a foreign crate is not allowed"
        ));
    }
    let raw = text(table, "first_good", &what)?;
    let first_good = Version::parse(raw).map_err(|e| {
        format!("{what}: `first_good` = \"{raw}\" is not one full semver version ({e}); a range is not allowed")
    })?;
    if !first_good.pre.is_empty() {
        return Err(format!(
            "{what}: `first_good` = \"{raw}\" is a pre-release; the floor must be a release version"
        ));
    }
    Ok(Row {
        krate: krate.to_owned(),
        first_good,
        reason: text(table, "reason", &what)?.to_owned(),
        advisory: text(table, "advisory", &what)?.to_owned(),
    })
}

/// Parse and validate a floor file.
///
/// # Errors
/// A sentence naming the first problem: bad TOML, a missing or unknown key, a duplicate crate, a foreign crate, a range or pre-release as `first_good`.
pub fn parse(source: &str) -> Result<Floor, String> {
    let top: Table = source
        .parse()
        .map_err(|e| format!("the floor file is not valid TOML: {e}"))?;
    for key in top.keys() {
        if key != "changed_by" && key != "floor" {
            return Err(format!(
                "the floor file has an unknown top-level key `{key}`"
            ));
        }
    }
    let changed_by = text(&top, "changed_by", "the floor file")?.to_owned();
    let list = match top.get("floor") {
        Some(Value::Array(list)) => list.as_slice(),
        Some(_) => {
            return Err("the key `floor` must be an array of tables (`[[floor]]`)".to_owned())
        }
        None => &[],
    };
    let mut rows: Vec<Row> = Vec::new();
    for (index, value) in list.iter().enumerate() {
        let Value::Table(table) = value else {
            return Err(format!("floor row {}: not a table", index + 1));
        };
        let parsed = row(table, index + 1)?;
        if rows.iter().any(|r| r.krate == parsed.krate) {
            return Err(format!(
                "the crate `{}` has more than one floor row (one row per crate)",
                parsed.krate
            ));
        }
        rows.push(parsed);
    }
    Ok(Floor { changed_by, rows })
}

/// Shrink-never: every crate of `pinned` is in `current` with `first_good` at least as high. One finding line per violation.
#[must_use]
pub fn shrink_findings(current: &Floor, pinned: &Floor) -> Vec<String> {
    pinned
        .rows
        .iter()
        .filter(|old| {
            !current
                .rows
                .iter()
                .any(|new| new.krate == old.krate && new.first_good >= old.first_good)
        })
        .map(|old| {
            format!(
                "floor: {} first_good lowered or removed against the pinned data",
                old.krate
            )
        })
        .collect()
}
