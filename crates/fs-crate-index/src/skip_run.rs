//! Pattern: Strategy (the index gate hands this object to the semver gate; the publisher-side path never has one, so it cannot apply a skip).
//!
//! What the semver gate needs to apply the `semver-skip` lines of ONE package: [`SkipRun::begin`] checks the lines against the manifest at the tag (stale = RED), asks K3
//! ([`crate::ci_job`]), says loudly what is not checked, and computes the feature list of each side. The call of `cargo-semver-checks` is changed only for a package that has a
//! line; for every other package the call stays as it is.

use std::io::Write;
use std::path::Path;

use anyhow::{ensure, Context, Result};

use crate::ci_job::GitHubApi;
use crate::ci_job::VerifiedOn;
use crate::features::FeatureGraph;
use crate::manifest;
use crate::skip::SemverSkip;
use crate::skip_package::PackageSkip;
use fs_tool_pointer_text::PointerRules;

/// The skip lines of the allow file and where the tag being indexed stands.
pub struct SkipRun<'a> {
    pub skips: &'a [SemverSkip],
    /// The `semver-skip-package` lines (generated pointers).
    pub package_skips: &'a [PackageSkip],
    /// The data the pointer floors read (`scan --tool-data`); `None` = a package skip is RED (nothing to judge the pointer by).
    pub pointers: Option<&'a PointerRules>,
    pub api: &'a dyn GitHubApi,
    pub repo: &'a str,
    pub tag: &'a str,
    pub commit: &'a str,
    /// `$GITHUB_STEP_SUMMARY` if set (the notice is appended on every run).
    pub summary: Option<&'a Path>,
}

/// The skips of one package, validated; knows the features to pass for the current side.
pub(crate) struct Applied {
    skipped: Vec<String>,
    current: Vec<String>,
}

impl SkipRun<'_> {
    /// Validates and announces the lines of `package`; `None` = the package has no line (nothing changes for it).
    ///
    /// # Errors
    /// A stale line (feature not in the manifest at the tag), K3 not green, or a skipped feature reachable from the passed ones.
    pub(crate) fn begin(&self, package: &str, source: &Path) -> Result<Option<Applied>> {
        let mine: Vec<&SemverSkip> = self.skips.iter().filter(|s| s.package == package).collect();
        if mine.is_empty() {
            return Ok(None);
        }
        let meta = manifest::metadata(source)?;
        let version = manifest::version_in(&meta, package)?;
        let notices: Vec<String> = mine.iter().map(|s| s.notice(&version)).collect();
        self.announce(&notices)?;
        let graph = FeatureGraph::from_metadata(&meta, package)?;
        for s in &mine {
            ensure!(
                graph.has(&s.feature),
                "stale semver-skip: {package} {version} has no feature `{}`",
                s.feature
            );
            s.checked_in
                .verified_on(self.api, self.repo, self.commit, self.tag)?;
        }
        let skipped: Vec<String> = mine.iter().map(|s| s.feature.clone()).collect();
        let current = graph.without(&skipped.iter().map(String::as_str).collect::<Vec<_>>())?;
        Ok(Some(Applied { skipped, current }))
    }

    /// Log and step summary (never silent, green or red).
    pub(crate) fn announce(&self, lines: &[String]) -> Result<()> {
        for l in lines {
            println!("{l}");
        }
        if let Some(path) = self.summary {
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .with_context(|| format!("cannot append to {}", path.display()))?;
            for l in lines {
                writeln!(f, "{l}")?;
            }
        }
        Ok(())
    }
}

impl Applied {
    /// The flags for `cargo-semver-checks`: explicit features only, each side its own list (the baseline from ITS manifest, minus the skipped ones it has).
    ///
    /// # Errors
    /// The baseline manifest is unreadable, or the skipped features are reachable on that side.
    pub(crate) fn flags(&self, package: &str, baseline_dir: &Path) -> Result<Vec<String>> {
        let meta = manifest::metadata(baseline_dir)?;
        let graph = FeatureGraph::from_metadata(&meta, package)?;
        let skipped: Vec<&str> = self.skipped.iter().map(String::as_str).collect();
        let baseline = graph
            .without(&skipped)
            .context("baseline side of the skip")?;
        let mut out = vec!["--only-explicit-features".to_string()];
        for (flag, list) in [
            ("--baseline-features", &baseline),
            ("--current-features", &self.current),
        ] {
            for f in list {
                out.push(flag.into());
                out.push(f.clone());
            }
        }
        Ok(out)
    }
}
