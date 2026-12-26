//! Pattern: Specification (which signer an attestation may come from: ONE listed pair of workflow and commit, nothing else).

use crate::attestation::HOSTNAME;

/// One accepted signer: a release workflow of one of our repos (`<repo>/<path>`) at one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    /// `<repo>/<path>` as `gh attestation verify --signer-workflow` and the signer URI name it.
    pub workflow: String,
    /// The 40-hex commit the signer ref points to.
    pub sha: String,
}

/// The signer of a certificate is ONE listed pair: the workflow of the URI (at a tag) and the commit of the digest must belong to the SAME
/// entry; a listed commit signing from another file or another repo is no listed signer.
///
/// # Errors
/// No listed pair has this commit, or none of the pairs with this commit is the workflow of the URI at a tag.
pub(crate) fn accept_signer(
    signer_uri: &str,
    signer_sha: &str,
    signers: &[Signer],
) -> Result<(), String> {
    let mut listed = signers.iter().filter(|s| s.sha == signer_sha).peekable();
    if listed.peek().is_none() {
        return Err(format!(
            "the signer commit {signer_sha} is not a listed release workflow"
        ));
    }
    if listed
        .any(|s| signer_uri.starts_with(&format!("https://{HOSTNAME}/{}@refs/tags/", s.workflow)))
    {
        Ok(())
    } else {
        Err(format!(
            "the signer {signer_uri:?} is not a listed release workflow at a tag"
        ))
    }
}
