//! Pattern: Specification (is this index equal to that one: every field of every row; `config.json` is its own line, never inside "equal").

use std::collections::BTreeMap;

use crate::row::Row;

/// How a generated index differs from a reference index (the old git index).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// `(name, version)` of every row that is missing, extra or different in any field.
    pub differing_rows: Vec<(String, String)>,
    /// `Some(note)` when `config.json` differs; reported apart, because its `dl` changes in R3.
    pub config_note: Option<String>,
    /// Number of rows in the generated folder.
    pub rows: usize,
    /// Number of rows in the reference folder.
    pub reference_rows: usize,
}

impl Comparison {
    /// All rows equal AND at least one row compared: an empty or misread folder is never an equality proof. `config.json` does not count.
    #[must_use]
    pub fn rows_equal(&self) -> bool {
        self.rows > 0 && self.rows == self.reference_rows && self.differing_rows.is_empty()
    }
}

/// Compare two index folders (path -> content).
#[must_use]
pub fn compare(
    generated: &BTreeMap<String, String>,
    reference: &BTreeMap<String, String>,
) -> Comparison {
    let a = rows_of(generated);
    let b = rows_of(reference);
    let mut differing: Vec<(String, String)> = a
        .iter()
        .filter(|(k, row)| b.get(*k) != Some(row))
        .map(|(k, _)| k.clone())
        .chain(b.keys().filter(|k| !a.contains_key(*k)).cloned())
        .collect();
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
    }
}

fn rows_of(folder: &BTreeMap<String, String>) -> BTreeMap<(String, String), Row> {
    let mut out = BTreeMap::new();
    for (path, text) in folder {
        if path == "config.json" {
            continue;
        }
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            if let Some(row) = Row::from_line(line) {
                out.insert((row.name.clone(), row.vers.clone()), row.normalized());
            }
        }
    }
    out
}
