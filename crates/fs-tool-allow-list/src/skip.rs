//! Pattern: Value Object (a `semver-skip` line is parsed ONCE at the edge into these objects; nobody downstream looks at a string and interprets it).
//!
//! `semver-skip <package> <feature> checked-in=<owner/repo>/<workflow-name>/<job-name> <reason, at least 3 words>` in `allowed-sources.txt`: the registry INDEX gate does not
//! semver-check this one opt-in feature of this one package, because the publisher CI job named in `checked-in=` does (with all features, before the tag). Names have no
//! spaces. Applied by [`crate::skip_run`]; never by the publisher-side `semver` subcommand.

use std::fmt;

use anyhow::{bail, ensure, Context, Result};
use semver::Version;

use crate::allow::name_ok;

/// The publisher CI job that semver-checks the crate with all features: `owner/repo/workflow-name/job-name`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedIn {
    pub repo: String,
    pub workflow: String,
    pub job: String,
}

impl CheckedIn {
    /// Parses `owner/repo/workflow/job`.
    ///
    /// # Errors
    /// Not four parts, or a part with unexpected characters.
    pub fn parse(text: &str) -> Result<Self> {
        let parts: Vec<&str> = text.split('/').collect();
        let [owner, repo, workflow, job] = parts[..] else {
            bail!("checked-in `{text}` is not <owner>/<repo>/<workflow-name>/<job-name>");
        };
        ensure!(
            [owner, repo, workflow, job].iter().all(|p| name_ok(p)),
            "checked-in `{text}`: a part is empty or has unexpected characters"
        );
        Ok(Self {
            repo: format!("{owner}/{repo}"),
            workflow: workflow.into(),
            job: job.into(),
        })
    }
}

impl fmt::Display for CheckedIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.repo, self.workflow, self.job)
    }
}

/// Why a feature is not checked here: at least three words, said aloud on every run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason(String);

impl Reason {
    /// # Errors
    /// Fewer than three words.
    pub fn parse(words: &[&str]) -> Result<Self> {
        ensure!(
            words.len() >= 3,
            "the reason needs at least 3 words, got {}",
            words.len()
        );
        Ok(Self(words.join(" ")))
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One `semver-skip` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemverSkip {
    pub package: String,
    pub feature: String,
    pub checked_in: CheckedIn,
    pub reason: Reason,
}

impl SemverSkip {
    /// The keyword that makes a line a skip line.
    pub const KEYWORD: &'static str = "semver-skip";

    /// Parses the words of a line (the keyword is the first word).
    ///
    /// # Errors
    /// Missing package, feature, `checked-in=` or reason, a bad name, or a reason under three words.
    pub fn parse(words: &[&str]) -> Result<Self> {
        let [_, package, feature, checked, reason @ ..] = words else {
            bail!("semver-skip needs <package> <feature> checked-in=<owner/repo/workflow/job> <reason>");
        };
        ensure!(
            name_ok(package) && name_ok(feature),
            "semver-skip: bad package or feature name"
        );
        let checked = checked
            .strip_prefix("checked-in=")
            .context("semver-skip: the third word must be checked-in=<owner/repo/workflow/job>")?;
        Ok(Self {
            package: (*package).into(),
            feature: (*feature).into(),
            checked_in: CheckedIn::parse(checked)?,
            reason: Reason::parse(reason)?,
        })
    }

    /// The loud sentence for the job log and the step summary.
    #[must_use]
    pub fn notice(&self, version: &Version) -> String {
        format!(
            "feature {} of {} {version} NOT semver-checked here (checked in {}): {}",
            self.feature, self.package, self.checked_in, self.reason
        )
    }
}
