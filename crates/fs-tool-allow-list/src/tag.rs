//! Pattern: Specification (the only ref a version is read from: a plain release tag, either the lockstep form `vX.Y.Z` or the per-crate form `<crate>-vX.Y.Z`).

use anyhow::{bail, ensure, Result};

/// What a release tag says: the version and, in the per-crate form, the ONE crate it releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagForm {
    /// `Some(crate)` for `<crate>-vX.Y.Z`; `None` for the lockstep form `vX.Y.Z` (every crate of the repo at that version).
    pub krate: Option<String>,
    pub version: String,
}

/// A plain version: three numbers, no leading zero, no pre-release, no build suffix.
fn plain(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
}

/// A crate name inside a tag: lower-case letters, digits, `-` and `_`, starting with a letter or digit (no slash, no space, no dot).
fn crate_ok(n: &str) -> bool {
    n.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && n.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The form of a tag ref: `refs/tags/v0.0.7` -> lockstep `0.0.7`; `refs/tags/fs-rpc-v0.14.5` -> crate `fs-rpc`, `0.14.5`. Everything else is refused.
///
/// # Errors
/// The ref is not a release tag (a branch, a pull request, an empty value, a pre-release or build suffix, a crate name that is no crate name).
pub fn form_of_ref(git_ref: &str) -> Result<TagForm> {
    let Some(tag) = git_ref.strip_prefix("refs/tags/") else {
        bail!("`{git_ref}` is not a tag run (refs/tags/vX.Y.Z or refs/tags/<crate>-vX.Y.Z): the registry is written only from a tag, never from a branch or by hand");
    };
    // the plain lockstep form first, so a crate whose name starts with `v` still reads as per-crate
    if let Some(v) = tag.strip_prefix('v').filter(|v| plain(v)) {
        return Ok(TagForm {
            krate: None,
            version: v.to_string(),
        });
    }
    let Some((name, v)) = tag.rsplit_once("-v") else {
        bail!("tag `{tag}` is neither vX.Y.Z nor <crate>-vX.Y.Z (digits only, no pre-release, no build suffix)");
    };
    ensure!(crate_ok(name), "tag `{tag}`: `{name}` is not a crate name");
    ensure!(
        plain(v),
        "tag `{tag}` is not <crate>-vX.Y.Z (digits only, no pre-release, no build suffix)"
    );
    Ok(TagForm {
        krate: Some(name.to_string()),
        version: v.to_string(),
    })
}

/// Version of a tag run: `refs/tags/v0.0.7` and `refs/tags/fs-rpc-v0.0.7` -> `0.0.7`. Everything else is refused.
///
/// # Errors
/// As [`form_of_ref`].
pub fn version_of_ref(git_ref: &str) -> Result<String> {
    form_of_ref(git_ref).map(|f| f.version)
}

/// The crate a per-crate tag names (`None` for the lockstep form).
///
/// # Errors
/// As [`form_of_ref`].
pub fn crate_of_ref(git_ref: &str) -> Result<Option<String>> {
    form_of_ref(git_ref).map(|f| f.krate)
}
