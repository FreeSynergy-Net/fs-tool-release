//! Pattern: Specification (the pruning step of a run: with locks the report shrinks to the kept versions; without locks it is untouched).

use fs_tool_index_generator::{newest, prune, Class, DroppedRow, Locked, Report};

use crate::write_index::RunError;

/// The report after the locks rule and the versions it dropped, each with the checksum it had, and the named lines of the versions that were pruned BEFORE any
/// index served them (a release the run just collected, class attested, that is older than the top of its series and no lock names: `pruned before serving:
/// <name> <version> (newer <top>)`). Only a version the old index holds goes to the dropped list: the compare checks that list against the reference, and a
/// version the reference never held is no entry of it. `None` = no pruning (the full index, nothing dropped, no line). A keep set that names nothing is RED:
/// "no lock was read" must never turn into "keep only the newest of every series".
///
/// The pruned report, the dropped rows of the dropped file and the lines of the versions pruned before serving.
pub type Pruned = (Report, Vec<DroppedRow>, Vec<String>);

/// # Errors
/// `locked` is `Some` but its locks name no version.
pub fn prune_run(report: Report, locked: Option<&Locked>) -> Result<Pruned, RunError> {
    let Some(locked) = locked else {
        return Ok((report, Vec::new(), Vec::new()));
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
    let classes = report.classes.clone();
    let (report, dropped) = prune(report, locked);
    let mut rows = Vec::new();
    let mut unserved = Vec::new();
    for (name, version) in dropped {
        let Some(sha256) = sums.get(&(name.clone(), version.clone())).cloned() else {
            continue;
        };
        if matches!(
            classes.get(&(name.clone(), version.clone())),
            Some(Class::Attested { .. })
        ) {
            unserved.push(format!(
                "pruned before serving: {name} {version} (newer {})",
                report
                    .rows
                    .get(&name)
                    .and_then(|r| newest(r))
                    .unwrap_or_else(|| "?".to_string())
            ));
        } else {
            rows.push(DroppedRow {
                name,
                version,
                sha256,
            });
        }
    }
    Ok((report, rows, unserved))
}
