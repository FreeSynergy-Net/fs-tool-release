//! Pattern: Specification – "may this child wait for these runs?": every named run is a sibling (a child of the same parent),
//! and following the `depends_on` edges never leads back to the child itself (no cycle). INTERIM: the edges live on the run
//! record until the Task module holds them (CUT-task-module.md section 2a).

use std::collections::BTreeSet;

use crate::runs::{RunError, RunId, RunRecord};

/// Checks the edges `own -> deps` against the `siblings`.
///
/// # Errors
/// `err.depends-unknown` for a run that is no sibling, `err.depends-cycle` when the edges lead back to `own`.
pub fn check(own: &RunId, deps: &[RunId], siblings: &[RunRecord]) -> Result<(), RunError> {
    for dep in deps {
        if dep != own && !siblings.iter().any(|s| s.id() == dep) {
            return Err(RunError::new("err.depends-unknown", &[dep.as_str()]));
        }
    }
    let mut seen: BTreeSet<&RunId> = BTreeSet::new();
    let mut open: Vec<&RunId> = deps.iter().collect();
    while let Some(next) = open.pop() {
        if next == own {
            return Err(RunError::new("err.depends-cycle", &[own.as_str()]));
        }
        if seen.insert(next) {
            if let Some(sibling) = siblings.iter().find(|s| s.id() == next) {
                open.extend(sibling.depends_on());
            }
        }
    }
    Ok(())
}
