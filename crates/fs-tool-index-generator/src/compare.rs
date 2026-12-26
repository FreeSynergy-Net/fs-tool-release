//! Pattern: Specification (is this index equal to that one: the WHOLE line of every row, canonical; `config.json` is its own line, never inside
//! "equal"). Nothing is dropped silently: a line that is not a version line, a duplicate and an extra key each become a named differing row.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::row::path_of;

/// How a generated index differs from a reference index (the old git index).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// `(name, version)` of every row that is missing, extra or different in any key; a line that is no version line, or a duplicate, is
    /// named `(path, "line N: reason")`.
    pub differing_rows: Vec<(String, String)>,
    /// `Some(note)` when `config.json` differs; reported apart, because its `dl` changes in R3.
    pub config_note: Option<String>,
    /// Number of rows in the generated folder.
    pub rows: usize,
    /// Number of rows in the reference folder.
    pub reference_rows: usize,
    /// Number of generated-only rows that the expected-additions list accepted (they are in `rows`, never in the reference).
    pub expected_rows: usize,
}

impl Comparison {
    /// All rows equal AND at least one row compared: an empty or misread folder is never an equality proof. `config.json` does not count.
    #[must_use]
    pub fn rows_equal(&self) -> bool {
        self.rows > 0
            && self.rows.checked_sub(self.expected_rows) == Some(self.reference_rows)
            && self.differing_rows.is_empty()
    }
}

/// One version that the generated index may hold and the reference does not: a line of the expected-additions list, by crate, version and checksum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    /// Crate name.
    pub name: String,
    /// Version.
    pub version: String,
    /// The checksum the generated row must carry.
    pub sha256: String,
}

/// Compare two index folders (path -> content); no row is expected to be extra.
#[must_use]
pub fn compare(
    generated: &BTreeMap<String, String>,
    reference: &BTreeMap<String, String>,
) -> Comparison {
    compare_expecting(generated, reference, &[])
}

/// Compare two index folders; a generated-only row is accepted ONLY when `expected` names it with the same checksum. A name alone never accepts a row.
/// Red (a differing row) are: a generated-only row that is not listed or has another checksum, a listed entry that was not generated, a listed entry
/// that the reference already holds (a stale entry), and an entry listed twice.
#[must_use]
pub fn compare_expecting(
    generated: &BTreeMap<String, String>,
    reference: &BTreeMap<String, String>,
    expected: &[Expected],
) -> Comparison {
    let mut differing: Vec<(String, String)> = Vec::new();
    let a = rows_of("generated", generated, &mut differing);
    let b = rows_of("reference", reference, &mut differing);
    let accepted = accept(&a, &b, expected, &mut differing);
    differing.extend(
        a.iter()
            .filter(|(k, row)| b.get(*k) != Some(row) && !accepted.contains(*k))
            .map(|(k, _)| k.clone()),
    );
    differing.extend(b.keys().filter(|k| !a.contains_key(*k)).cloned());
    differing.sort();
    differing.dedup();
    let config_note = match (generated.get("config.json"), reference.get("config.json")) {
        (Some(x), Some(y)) if x == y => None,
        (None, None) => None,
        _ => Some("config.json differs or is missing on one side".into()),
    };
    Comparison {
        differing_rows: differing,
        config_note,
        rows: a.len(),
        reference_rows: b.len(),
        expected_rows: accepted.len(),
    }
}

type Rows = BTreeMap<(String, String), Value>;

/// The listed versions that are rightly extra: generated, not in the reference, same checksum. Every other listed entry is a problem.
fn accept(
    generated: &Rows,
    reference: &Rows,
    expected: &[Expected],
    problems: &mut Vec<(String, String)>,
) -> BTreeSet<(String, String)> {
    let mut accepted = BTreeSet::new();
    for e in expected {
        let key = (e.name.clone(), e.version.clone());
        let why = if accepted.contains(&key) {
            Some("listed twice in the expected additions")
        } else if reference.contains_key(&key) {
            Some("listed as an addition, but the reference already holds it (stale entry)")
        } else {
            match generated.get(&key) {
                None => Some("listed as an addition, but not generated"),
                Some(row) if row.get("cksum").and_then(Value::as_str) != Some(&e.sha256) => {
                    Some("generated with another checksum than the expected addition")
                }
                Some(_) => None,
            }
        };
        match why {
            Some(why) => problems.push((e.name.clone(), format!("{}: {why}", e.version))),
            None => {
                accepted.insert(key);
            }
        }
    }
    accepted
}

/// The rows of a folder by `(name, vers)` as canonical values; every problem is pushed to `problems`, never skipped.
fn rows_of(
    side: &str,
    folder: &BTreeMap<String, String>,
    problems: &mut Vec<(String, String)>,
) -> BTreeMap<(String, String), Value> {
    let mut out = BTreeMap::new();
    for (path, text) in folder {
        if path == "config.json" {
            continue;
        }
        for (n, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            match canonical(line) {
                Ok((key, value)) => {
                    if *path != path_of(&key.0) {
                        problems.push((
                            path.clone(),
                            format!(
                                "{side} line {}: the row of {} sits in the wrong file",
                                n + 1,
                                key.0
                            ),
                        ));
                    }
                    if out.insert(key, value).is_some() {
                        problems.push((
                            path.clone(),
                            format!("{side} line {}: duplicate version", n + 1),
                        ));
                    }
                }
                Err(why) => problems.push((path.clone(), format!("{side} line {}: {why}", n + 1))),
            }
        }
    }
    out
}

/// One index line as `(name, vers)` and a canonical value: keys sorted (`serde_json`), null and default-only keys removed, dependencies sorted.
fn canonical(line: &str) -> Result<((String, String), Value), String> {
    let mut v: Value = serde_json::from_str(line).map_err(|e| format!("not JSON: {e}"))?;
    let obj = v.as_object_mut().ok_or("not a JSON object")?;
    let name = obj
        .get("name")
        .and_then(Value::as_str)
        .ok_or("no name")?
        .to_string();
    let vers = obj
        .get("vers")
        .and_then(Value::as_str)
        .ok_or("no vers")?
        .to_string();
    obj.retain(|_, val| !val.is_null());
    if obj
        .get("features2")
        .is_some_and(|f| f.as_object().is_some_and(serde_json::Map::is_empty))
    {
        obj.remove("features2");
    }
    if obj.get("v").is_some_and(|f| f == 1) {
        obj.remove("v");
    }
    if let Some(Value::Array(deps)) = obj.get_mut("deps") {
        for dep in deps.iter_mut() {
            if let Some(d) = dep.as_object_mut() {
                d.retain(|_, val| !val.is_null());
                if let Some(Value::Array(f)) = d.get_mut("features") {
                    f.sort_by_key(ToString::to_string);
                }
            }
        }
        deps.sort_by_key(ToString::to_string);
    }
    Ok(((name, vers), v))
}
