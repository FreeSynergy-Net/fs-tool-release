//! Pattern: Specification (which signer an attestation may come from: ONE listed pair of workflow and commit, nothing else).

use crate::attestation::HOSTNAME;

/// One accepted signer: a release workflow of one of our repos (`<repo>/<path>`) at one commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    /// `<repo>/<path>` as `gh attestation verify --signer-workflow` and the signer URI name it.
    pub workflow: String,
    /// The release tag of the signer ref, or empty: with a tag the URI may end in exactly `@refs/tags/<tag>`; with or without one it may end in
    /// exactly `@<sha>` (a caller that pins the reusable workflow by commit, as every library release of ours does).
    pub tag: String,
    /// The 40-hex commit the signer ref points to.
    pub sha: String,
}

/// The signer of a certificate is ONE listed pair: the workflow and the tag of the URI and the commit of the digest must belong to the SAME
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
    // the ref of the URI is the listed commit itself (a 40-hex ref can only be that commit) or the listed tag; never a branch
    let at_listed_ref = |s: &Signer| {
        let base = format!("https://{HOSTNAME}/{}", s.workflow);
        signer_uri == format!("{base}@{}", s.sha)
            || (!s.tag.is_empty() && signer_uri == format!("{base}@refs/tags/{}", s.tag))
    };
    if listed.any(at_listed_ref) {
        Ok(())
    } else {
        Err(format!(
            "the signer {signer_uri:?} is not a listed release workflow at its listed commit or tag"
        ))
    }
}
