//! Pattern: Specification (the ONE security list `data/security-list.toml`, read from `origin/main` of the release checkout like `.fs/preapproved.toml`; here: its `[org-rule]` table).
//!
//! Floors in code: an unreadable, missing or unparsable file, or one without a valid `[org-rule]`, admits NO repo by the org rule (fail closed: every repo then needs an explicit entry).

use std::path::Path;

use serde::Deserialize;

use crate::ctx::Ctx;
use crate::git;
use crate::org_rule::OrgRule;
use crate::preapproved::LIST_BRANCH;
use fs_tool_sys::outcome::Stop;

/// The part of the file this reader needs; the other tables (`approval`, `modules`) are read by the release workflow and the catalog.
#[derive(Debug, Deserialize)]
struct Security {
    /// The reference of the last change (two advisors); it is the `changed_by` of the org rule too.
    #[serde(default)]
    changed_by: String,
    #[serde(default, rename = "org-rule")]
    org_rule: Option<OrgRule>,
}

/// The org rule of `data/security-list.toml` on `origin/main`: `Ok(None)` (no org rule, fail closed) when the file is missing or says none; a RED stop when it is there but invalid.
///
/// # Errors
/// [`Stop::Red`] when the file exists but cannot be parsed, or its `[org-rule]` does not name two advisors.
pub fn org_rule(ctx: &Ctx, dir: &Path) -> Result<Option<OrgRule>, Stop> {
    let spec = format!("refs/remotes/origin/{LIST_BRANCH}:data/security-list.toml");
    let o = git::raw(ctx, dir, &["show", &spec])?;
    if !o.ok() {
        eprintln!("warning: data/security-list.toml is not on origin/{LIST_BRANCH}: no org rule, every repo needs an explicit entry (fail closed)");
        return Ok(None);
    }
    parse(&o.stdout)
}

/// The org rule of a file text.
///
/// # Errors
/// [`Stop::Red`] as in [`org_rule`].
pub fn parse(text: &str) -> Result<Option<OrgRule>, Stop> {
    let mut file: Security =
        toml::from_str(text).map_err(|e| Stop::red(format!("data/security-list.toml: {e}")))?;
    if let Some(r) = file.org_rule.as_mut() {
        if r.changed_by.is_empty() {
            r.changed_by.clone_from(&file.changed_by);
        }
    }
    if let Some(r) = &file.org_rule {
        r.validate()
            .map_err(|e| Stop::red(format!("data/security-list.toml: {e}")))?;
    }
    Ok(file.org_rule)
}
