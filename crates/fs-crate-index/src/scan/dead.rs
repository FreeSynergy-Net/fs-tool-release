//! Pattern: Pipeline step "dead tags" - takes the tags of the `dead-tag` lines out of the collected tags of one repo, after proving that each line is still true.

use std::path::Path;

use anyhow::{bail, Result};

use super::tag::{in_index, recorded_commit};
use super::ScanReport;
use crate::allow::TagInfo;
use crate::dead::DeadTag;
use crate::plan::RepoPlan;

/// The tags of `plan.repo` without its dead ones; every use is said in the report and on stdout.
///
/// # Errors
/// A stale line: its tag is not there any more, lies below the first version of the repo, or IS in the registry (entered under a package of the repo, or recorded in a commit message).
pub(super) fn without_dead(
    reg: &Path,
    plan: &RepoPlan,
    dead: &[DeadTag],
    tags: Vec<TagInfo>,
    report: &mut ScanReport,
) -> Result<Vec<TagInfo>> {
    let mine: Vec<&DeadTag> = dead.iter().filter(|d| d.repo == plan.repo).collect();
    for d in &mine {
        let Some(t) = tags.iter().find(|t| d.is(&plan.repo, &t.name)) else {
            bail!("stale {d}: the tag is not in the repo any more, remove the line");
        };
        if plan.first().is_some_and(|f| &t.version < f) {
            bail!("stale {d}: the tag is below the first version of the repo, remove the line");
        }
        if recorded_commit(reg, &plan.repo, &t.name)?.is_some() {
            bail!("{d}: the tag IS in the registry (recorded in a commit message), it is not dead");
        }
        for (package, _) in &plan.packages {
            if in_index(reg, package, &t.version)? {
                bail!(
                    "{d}: {package} {} IS in the registry, the tag is not dead",
                    t.version
                );
            }
        }
        let note = d.notice();
        println!("{note}");
        report.notes.push(note);
        report.dead_tags_used += 1;
    }
    Ok(tags
        .into_iter()
        .filter(|t| !mine.iter().any(|d| d.is(&plan.repo, &t.name)))
        .collect())
}
