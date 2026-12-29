//! Pattern: Value object check (the two certificate fields that say HOW the run was started: the trigger and the workflow file of the repo).

use crate::attestation::{text, Expect, HOSTNAME};

/// The run that built the file was started by a tag push or by hand, never by a pull request or a schedule, and its workflow file is the caller
/// `.github/workflows/release.yml` of THIS repo at the tag (`slug` is the name the certificate gives the repo: the current one or a former one).
///
/// # Errors
/// A missing or other trigger, or a build config that is not the release caller of the repo at the tag.
pub(crate) fn pinned_build(
    cert: &serde_json::Value,
    expect: &Expect,
    slug: &str,
) -> Result<(), String> {
    let trigger = text(cert, "buildTrigger")?;
    if !matches!(trigger, "push" | "workflow_dispatch") {
        return Err(format!(
            "the build trigger {trigger:?} is not push or workflow_dispatch"
        ));
    }
    let config = text(cert, "buildConfigURI")?;
    let file = format!("https://{HOSTNAME}/{slug}/.github/workflows/release.yml");
    let at_tag = format!("@refs/tags/{}", expect.tag);
    if config.strip_prefix(&file) == Some(&at_tag) {
        Ok(())
    } else {
        Err(format!(
            "the build config {config:?} is not the release caller of {slug} at {}",
            expect.tag
        ))
    }
}
