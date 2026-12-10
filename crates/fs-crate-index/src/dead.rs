//! Pattern: Value Object (a `dead-tag` line is parsed ONCE at the edge into this object; nobody downstream looks at a string and interprets it).
//!
//! `dead-tag <owner/repo> <vX.Y.Z> <reason, at least 3 words>` in `allowed-sources.txt`: that exact tag of that exact repo never entered the registry and never will. The scan
//! ([`crate::scan`]) treats it as absent: not collected, not ordered, not a baseline. FAIL CLOSED: a malformed line, a repo on no source line, a tag that is not `vX.Y.Z`
//! (no pattern, no wildcard), a duplicate, a tag that is gone, below the first version of the repo, or already in the registry = the run stops. Only the allow file can hold it.

use std::fmt;

use anyhow::{bail, ensure, Result};
use semver::Version;

use crate::allow::name_ok;
use crate::skip::Reason;

/// One `dead-tag` line: the exact (repo, tag) pair and why it is dead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadTag {
    pub repo: String,
    pub version: Version,
    pub reason: Reason,
}

impl DeadTag {
    /// The keyword that makes a line a dead-tag line.
    pub const KEYWORD: &'static str = "dead-tag";

    /// Parses the words of a line (the keyword is the first word).
    ///
    /// # Errors
    /// Missing repo, tag or reason, a bad repo name, a tag that is not exactly `vX.Y.Z`, or a reason under three words.
    pub fn parse(words: &[&str]) -> Result<Self> {
        let [_, repo, tag, reason @ ..] = words else {
            bail!("dead-tag needs <owner/repo> <vX.Y.Z> <reason of at least 3 words>");
        };
        let repo_ok = repo
            .split_once('/')
            .is_some_and(|(o, r)| name_ok(o) && name_ok(r) && !r.contains('/'));
        ensure!(repo_ok, "dead-tag: `{repo}` is not owner/repo");
        let version = tag
            .strip_prefix('v')
            .and_then(|v| Version::parse(v).ok())
            .filter(|v| v.pre.is_empty() && v.build.is_empty() && format!("v{v}") == *tag);
        let Some(version) = version else {
            bail!(
                "dead-tag: `{tag}` is not one exact release tag vX.Y.Z (no pattern, no wildcard)"
            );
        };
        Ok(Self {
            repo: (*repo).into(),
            version,
            reason: Reason::parse(reason)?,
        })
    }

    /// The tag name as git shows it.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("v{}", self.version)
    }

    /// Whether this line is about exactly this (repo, tag) pair.
    #[must_use]
    pub fn is(&self, repo: &str, tag: &str) -> bool {
        self.repo == repo && self.tag() == tag
    }

    /// The loud sentence for the log, the report and the summary count.
    #[must_use]
    pub fn notice(&self) -> String {
        format!(
            "dead-tag: {} {} skipped ({})",
            self.repo,
            self.tag(),
            self.reason
        )
    }
}

impl fmt::Display for DeadTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "dead-tag {} {}", self.repo, self.tag())
    }
}
