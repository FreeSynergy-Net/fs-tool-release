//! Pattern: Specification (which name of the repo a certificate may carry: the current slug, or a former one that `data/former-repo-names.toml` lists
//! for this repo id; the source repo, the run and the release caller must then ALL name that one slug).

use crate::attestation::{text, Expect, HOSTNAME};

/// The slug the certificate gives the source repo: the current slug of `expect`, or one of its former slugs. A former slug is accepted only when
/// the certificate also names our org as the owner (by its numeric id); the repo id is compared by the caller against the live id.
///
/// # Errors
/// The source repo is neither the current slug nor a listed former one, or the owner of a former slug is not our org.
pub(crate) fn certificate_slug(
    cert: &serde_json::Value,
    expect: &Expect,
) -> Result<String, String> {
    let uri = text(cert, "sourceRepositoryURI")?;
    let current = format!("https://{HOSTNAME}/{}", expect.repo_slug);
    if uri == current {
        return Ok(expect.repo_slug.clone());
    }
    let Some(former) = expect
        .former_slugs
        .iter()
        .find(|f| uri == format!("https://{HOSTNAME}/{f}"))
    else {
        return Err(format!("the source repo is {uri:?}, expected {current:?}"));
    };
    let owner = text(cert, "sourceRepositoryOwnerIdentifier")?;
    if owner != expect.org_id.to_string() {
        return Err(format!(
            "the owner of the former repo {former} is {owner:?}, expected the org id {}",
            expect.org_id
        ));
    }
    Ok(former.clone())
}
