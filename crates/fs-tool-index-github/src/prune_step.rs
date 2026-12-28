//! Pattern: Specification (the pruning step of a run: with locks the report shrinks to the kept versions; without locks it is untouched).

use fs_tool_index_generator::{prune, Locked, Report};

use crate::write_index::RunError;

/// The report after the locks rule, and how many versions it dropped. `None` = no pruning (the full index). A keep set that names nothing is RED:
/// "no lock was read" must never turn into "keep only the newest of every series".
///
/// # Errors
/// `locked` is `Some` but names no version.
pub fn prune_run(report: Report, locked: Option<&Locked>) -> Result<(Report, usize), RunError> {
    let Some(locked) = locked else {
        return Ok((report, 0));
    };
    if locked.is_empty() {
        return Err(RunError::Red(
            "RED, nothing written: the locks name no version (no lock was read)".to_string(),
        ));
    }
    let (report, dropped) = prune(report, locked);
    Ok((report, dropped.len()))
}
