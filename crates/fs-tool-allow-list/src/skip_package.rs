//! Pattern: Value Object (a `semver-skip-package` line is parsed ONCE at the edge into this object; nobody downstream looks at a string and interprets it).
//!
//! `semver-skip-package <package> checked-in=<owner/repo>/<workflow-name>/<job-name> <reason, at least 3 words>` in `allowed-sources.txt`: the registry INDEX gate does not
//! semver-check this one package, a generated pointer crate (`pub use <new>::*`, which `cargo-semver-checks` cannot follow), because the publisher CI job named in
//! `checked-in=` (the pointer probe) does. The floors are applied by [`crate::skip_pointer`]; the line is removed again with the retirement of the old name (R-7).

use anyhow::{bail, ensure, Context, Result};
use semver::Version;

use crate::allow::name_ok;
use crate::skip::{CheckedIn, Reason};

/// One `semver-skip-package` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageSkip {
    pub package: String,
    pub checked_in: CheckedIn,
    pub reason: Reason,
}

impl PackageSkip {
    /// The keyword that makes a line a package skip line.
    pub const KEYWORD: &'static str = "semver-skip-package";

    /// Parses the words of a line (the keyword is the first word).
    ///
    /// # Errors
    /// Missing package, `checked-in=` or reason, a bad name, or a reason under three words.
    pub fn parse(words: &[&str]) -> Result<Self> {
        let [_, package, checked, reason @ ..] = words else {
            bail!(
                "semver-skip-package needs <package> checked-in=<owner/repo/workflow/job> <reason>"
            );
        };
        ensure!(name_ok(package), "semver-skip-package: bad package name");
        let checked = checked.strip_prefix("checked-in=").context(
            "semver-skip-package: the second word must be checked-in=<owner/repo/workflow/job>",
        )?;
        Ok(Self {
            package: (*package).into(),
            checked_in: CheckedIn::parse(checked)?,
            reason: Reason::parse(reason)?,
        })
    }

    /// The loud sentence for the job log and the step summary.
    #[must_use]
    pub fn notice(&self, version: &Version) -> String {
        format!(
            "package {} {version} NOT semver-checked here (generated pointer, checked in {}): {}",
            self.package, self.checked_in, self.reason
        )
    }
}
