//! The run of the gate: floor file (and pinned file) -> shrink-never findings + lock and manifest findings.
//!
//! Pattern: Pipes and Filters (see the crate doc).

use std::fs;
use std::path::Path;

/// The result of a run: one line per finding (empty = green).
#[derive(Debug, Default)]
pub struct Report {
    /// The finding lines, ready to print.
    pub findings: Vec<String>,
}

fn read_floor(path: &Path) -> Result<crate::floor::Floor, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read the floor file {}: {e}", path.display()))?;
    crate::floor::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Run the gate on `root` with the floor file `floor_path` and, optionally, the pinned floor file.
///
/// # Errors
/// The gate could not run (bad data file, unreadable or unparseable input): the caller treats it as RED.
pub fn check(root: &Path, floor_path: &Path, pinned: Option<&Path>) -> Result<Report, String> {
    let current = read_floor(floor_path)?;
    let mut findings = Vec::new();
    if let Some(pinned) = pinned {
        findings.extend(crate::floor::shrink_findings(
            &current,
            &read_floor(pinned)?,
        ));
    }
    findings.extend(crate::scan::tree(root, &current.rows)?);
    Ok(Report { findings })
}
