//! Pattern: Value object (the versions that a pruned index left out, with the checksum they had: the memory that keeps a dropped version from coming back under the same number with other bytes).
//!
//! The file is TAB separated, one line `name version sha256` per version, sorted by name and version, no other line, no comment.

use std::collections::BTreeSet;
use std::fmt::Write as _;

/// One dropped version.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DroppedRow {
    /// Crate name.
    pub name: String,
    /// Version.
    pub version: String,
    /// The checksum the row had when it was dropped.
    pub sha256: String,
}

/// The text of the dropped file for `rows` (sorted and without doubles, so the same set gives the same bytes).
#[must_use]
pub fn render_dropped_file(rows: &[DroppedRow]) -> String {
    let sorted: BTreeSet<&DroppedRow> = rows.iter().collect();
    let mut out = String::new();
    for r in sorted {
        let _ = writeln!(out, "{}\t{}\t{}", r.name, r.version, r.sha256);
    }
    out
}

/// Reads the dropped file strictly.
///
/// # Errors
/// A line without exactly three TAB separated fields, a checksum that is not 64 lower-case hex digits, an empty name or version, a line out of order
/// or the same version twice.
pub fn parse_dropped_file(text: &str) -> Result<Vec<DroppedRow>, String> {
    let mut rows: Vec<DroppedRow> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        let [name, version, sha] = f[..] else {
            return Err(format!(
                "line {}: need name, version and sha256 separated by TABs",
                n + 1
            ));
        };
        let hex = sha.len() == 64 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if name.is_empty() || version.is_empty() || !hex {
            return Err(format!(
                "line {}: empty name or version, or no 64-hex sha256",
                n + 1
            ));
        }
        let row = DroppedRow {
            name: name.into(),
            version: version.into(),
            sha256: sha.into(),
        };
        if let Some(last) = rows.last() {
            if (&last.name, &last.version) >= (&row.name, &row.version) {
                return Err(format!("line {}: out of order or a version twice", n + 1));
            }
        }
        rows.push(row);
    }
    Ok(rows)
}
