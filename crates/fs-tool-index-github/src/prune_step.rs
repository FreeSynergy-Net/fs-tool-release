//! Pattern: Specification (the pruning step of a run: with locks the report shrinks to the kept versions; without locks it is untouched).

use fs_tool_index_generator::{prune, DroppedRow, Locked, Report};

use crate::write_index::RunError;

/// The report after the locks rule and the versions it dropped, each with the checksum it had. `None` = no pruning (the full index, nothing dropped). A
/// keep set that names nothing is RED: "no lock was read" must never turn into "keep only the newest of every series".
///
/// # Errors
/// `locked` is `Some` but its locks name no version.
pub fn prune_run(
    report: Report,
    locked: Option<&Locked>,
) -> Result<(Report, Vec<DroppedRow>), RunError> {
    let Some(locked) = locked else {
        return Ok((report, Vec::new()));
    };
    if locked.is_empty() {
        return Err(RunError::Red(
            "RED, nothing written: the locks name no version (no lock was read)".to_string(),
        ));
    }
    let sums: std::collections::BTreeMap<(String, String), String> = report
        .rows
        .values()
        .flatten()
        .map(|r| ((r.name.clone(), r.vers.clone()), r.cksum.clone()))
        .collect();
    let (report, dropped) = prune(report, locked);
    let rows = dropped
        .into_iter()
        .filter_map(|(name, version)| {
            let sha256 = sums.get(&(name.clone(), version.clone()))?.clone();
            Some(DroppedRow {
                name,
                version,
                sha256,
            })
        })
        .collect();
    Ok((report, rows))
}
