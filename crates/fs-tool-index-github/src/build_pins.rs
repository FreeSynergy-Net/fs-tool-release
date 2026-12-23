//! Pattern: Value object check (the two certificate fields that say HOW the run was started: the trigger and the workflow file of the repo).

use crate::attestation::{text, Expect, HOSTNAME};

/// The run that built the file was started by a tag push or by hand, never by a pull request or a schedule, and its workflow file is one of
/// THIS repo's workflows at the tag.
///
/// # Errors
/// A missing or other trigger, or a build config that is not a workflow of the repo at the tag.
pub(crate) fn pinned_build(cert: &serde_json::Value, expect: &Expect) -> Result<(), String> {
    let trigger = text(cert, "buildTrigger")?;
    if !matches!(trigger, "push" | "workflow_dispatch") {
        return Err(format!(
            "the build trigger {trigger:?} is not push or workflow_dispatch"
        ));
    }
    let config = text(cert, "buildConfigURI")?;
    let folder = format!("https://{HOSTNAME}/{}/.github/workflows/", expect.repo_slug);
    let at_tag = format!("@refs/tags/{}", expect.tag);
    if config.starts_with(&folder) && config.ends_with(&at_tag) {
        Ok(())
    } else {
        Err(format!(
            "the build config {config:?} is not a workflow of {} at {}",
            expect.repo_slug, expect.tag
        ))
    }
}
