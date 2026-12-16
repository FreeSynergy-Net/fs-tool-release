//! Pattern: Specification (the floors of a `semver-skip-package` line, each one a yes or a red sentence; the text of the pointer is NOT written here: it is
//! `fs_tool_pointer_text::expected`, the one definition that `fs-release check-pointers --write` also uses).
//!
//! F1 the package is a row of `retired-crate-names.tsv` AND a published row of `rename-stage2-map.toml` of the repo being indexed (no leftover line), and its
//! `Cargo.toml` and `src/lib.rs` in the tag's source tree are BYTE-EQUAL to the generated text; F2 the named CI job is green on the tag commit (K3, the code of
//! the feature skip). Nothing else is skipped: anything that does not fit is RED.

use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use fs_tool_pointer_text::{expected, PointerRules};
use semver::Version;
use serde_json::Value;

use crate::ci_job::VerifiedOn;
use crate::manifest;
use crate::skip_run::SkipRun;

/// The files of a pointer member that are compared (the README is generated too but carries no code).
const CHECKED: [&str; 2] = ["Cargo.toml", "src/lib.rs"];

impl SkipRun<'_> {
    /// Validates and announces the `semver-skip-package` line of `package`; `None` = the package has no such line (nothing changes for it).
    ///
    /// # Errors
    /// No pointer data was given, the package is not a retired name or has no published row of this repo, the member differs from the generated text by ONE byte,
    /// or the CI job is not green on the tag commit.
    pub(crate) fn begin_package(&self, package: &str, source: &Path) -> Result<Option<Version>> {
        let Some(line) = self.package_skips.iter().find(|s| s.package == package) else {
            return Ok(None);
        };
        let meta = manifest::metadata(source)?;
        let version = manifest::version_in(&meta, package)?;
        self.announce(&[line.notice(&version)])?;
        let rules = self.pointers.context(
            "semver-skip-package needs the data of the tool (`scan --tool-data <dir>`: rename-stage2-map.toml, retired-crate-names.tsv)",
        )?;
        verify_pointer(rules, self.repo, package, &version, &meta)?;
        line.checked_in
            .verified_on(self.api, self.repo, self.commit, self.tag)?;
        Ok(Some(version))
    }
}

/// F1: retired name, published row of this repo, member text byte-equal.
fn verify_pointer(
    rules: &PointerRules,
    repo: &str,
    package: &str,
    version: &Version,
    meta: &Value,
) -> Result<()> {
    ensure!(
        rules.retired.contains(package),
        "not a pointer: `{package}` is no row of retired-crate-names.tsv, so a semver-skip-package line must not name it"
    );
    let repo_name = repo.rsplit('/').next().unwrap_or(repo);
    let pair = rules
        .map
        .pairs
        .iter()
        .find(|p| p.old == package && p.repo == repo_name)
        .with_context(|| format!("no published row (published = true) for `{package}` of repo `{repo_name}` in rename-stage2-map.toml: a leftover line, R-7 removes it"))?;
    let root = canonical(Path::new(
        meta["workspace_root"]
            .as_str()
            .context("cargo metadata has no workspace_root")?,
    ))?;
    let member = root.join(&rules.map.data.members_dir).join(package);
    ensure!(
        manifest_dir(meta, package)? == member,
        "not a pointer: `{package}` is not the member `{}/{package}` of the tag's workspace",
        rules.map.data.members_dir
    );
    let (new_dir, features) = new_crate(meta, &pair.new, &root)?;
    for (rel, text) in expected(
        pair,
        &rules.map.data,
        &version.to_string(),
        &new_dir,
        &features,
    ) {
        if CHECKED.contains(&rel) {
            same_bytes(&member.join(rel), &text, package, rel)?;
        }
    }
    Ok(())
}

/// The folder of the manifest of `package` in the metadata (canonical).
fn manifest_dir(meta: &Value, package: &str) -> Result<PathBuf> {
    let path = package_row(meta, package)?["manifest_path"]
        .as_str()
        .with_context(|| format!("`{package}` has no manifest_path"))?;
    canonical(Path::new(path).parent().unwrap_or(Path::new("")))
}

fn package_row<'v>(meta: &'v Value, package: &str) -> Result<&'v Value> {
    meta["packages"]
        .as_array()
        .and_then(|all| all.iter().find(|p| p["name"] == package))
        .with_context(|| format!("package `{package}` is not in the source workspace"))
}

fn canonical(p: &Path) -> Result<PathBuf> {
    p.canonicalize()
        .with_context(|| format!("cannot read {}", p.display()))
}

/// Folder of the new crate relative to the workspace root, and its features except `default` (what the generated text takes).
fn new_crate(meta: &Value, new: &str, root: &Path) -> Result<(String, Vec<String>)> {
    let dir = manifest_dir(meta, new)?;
    let rel = dir
        .strip_prefix(root)
        .with_context(|| format!("the crate `{new}` is outside the workspace"))?;
    let mut features: Vec<String> = package_row(meta, new)?["features"]
        .as_object()
        .map_or_else(Vec::new, |f| {
            f.keys().filter(|k| *k != "default").cloned().collect()
        });
    features.sort();
    Ok((rel.to_string_lossy().replace('\\', "/"), features))
}

fn same_bytes(path: &Path, want: &str, package: &str, rel: &str) -> Result<()> {
    let have = std::fs::read(path)
        .with_context(|| format!("not a pointer: {} is missing", path.display()))?;
    if have != want.as_bytes() {
        let at = have
            .iter()
            .zip(want.as_bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(have.len().min(want.len()));
        bail!("not a pointer: `{package}` {rel} differs from the generated text (first difference at byte {at}); only `fs-release check-pointers --write` writes it");
    }
    Ok(())
}
