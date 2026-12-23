//! Pattern: Value object (the release profile of a repo, `.fs/release.toml`: which runs must be green).

use serde::Deserialize;

use crate::ctx::Ctx;
use crate::git;
use fs_tool_sys::outcome::Stop;

/// One OS family and the workflows that run its build and test legs (`linux = ["check"]`, `windows = ["windows"]`).
/// Pattern: Value object. The FIRST family of the list is the one landing and pinning wait for; the others gate the tag.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OsFamily {
    /// The family's name (`linux`, `windows`, `macos` ...): data, never an enum.
    pub name: String,
    /// The workflows of this family; each must also be listed in `required`.
    pub workflows: Vec<String>,
}

/// What a repo says about its own release: the workflow runs that must exist and be green for its head commit.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    /// Workflow names (`check`, `lint`, `typing-test` for UI repos).
    pub required: Vec<String>,
    /// Workflows that do not apply to this repo (e.g. `release` of a library); the only runs `all-green` accepts as `skipped`.
    #[serde(default)]
    pub not_applicable: Vec<String>,
    /// Workflows whose FULL run (the one the push of a branch skips on purpose, e.g. the Windows legs) must be a real `success` of
    /// event `workflow_dispatch` at exactly the head before a landing; the landing starts it itself (CI relief CR-2).
    #[serde(default)]
    pub full_on_land: Vec<String>,
    /// The per-OS legs by family, the first family first (item 82): landing and pinning need only the first family green (the
    /// others may still run); the tag needs every family green at the same sha. Empty: every required run is one group, as before.
    #[serde(default)]
    pub os_families: Vec<OsFamily>,
}

impl Profile {
    /// The OS families are trusted data, so they are checked once here: every family workflow is a required run (else its missing
    /// run would never block, and a first-family workflow would not be waited for at all), the first family is not empty (else the
    /// land waits for nothing) and no workflow stands in two families (else one run would count for both).
    ///
    /// # Errors
    /// [`Stop::Red`] naming the family and the workflow.
    pub fn check_families(&self) -> Result<(), Stop> {
        let listed =
            |list: &[String], name: &str| list.iter().any(|n| n.eq_ignore_ascii_case(name));
        if let Some(first) = self.os_families.first() {
            if first.workflows.is_empty() {
                return Err(Stop::red(format!(
                    ".fs/release.toml: the first OS family {} lists no workflow (landing would wait for nothing)",
                    first.name
                )));
            }
        }
        for (at, family) in self.os_families.iter().enumerate() {
            for workflow in &family.workflows {
                if !listed(&self.required, workflow) {
                    return Err(Stop::red(format!(
                        ".fs/release.toml: workflow {workflow} of OS family {} is not in `required`",
                        family.name
                    )));
                }
                if let Some(other) = self.os_families[..at]
                    .iter()
                    .find(|o| listed(&o.workflows, workflow))
                {
                    return Err(Stop::red(format!(
                        ".fs/release.toml: workflow {workflow} is in two OS families ({} and {})",
                        other.name, family.name
                    )));
                }
            }
        }
        Ok(())
    }

    /// As [`Profile::load`], but a commit without `.fs/release.toml` is `None` (the caller applies its standard rule).
    ///
    /// # Errors
    /// [`Stop::Red`] when the file exists but is damaged or lists no required run.
    pub fn load_optional(ctx: &Ctx, sha: &str) -> Result<Option<Profile>, Stop> {
        let spec = format!("{sha}:.fs/release.toml");
        let o = git::raw(ctx, &ctx.target.repo_dir, &["show", &spec])?;
        if !o.ok() {
            return Ok(None);
        }
        let p: Profile = toml::from_str(&o.stdout)
            .map_err(|e| Stop::red(format!(".fs/release.toml at {sha}: {e}")))?;
        if p.required.is_empty() {
            return Err(Stop::red(
                ".fs/release.toml lists no required run (empty list)",
            ));
        }
        p.check_families()?;
        Ok(Some(p))
    }

    /// Reads `.fs/release.toml` as it is IN the commit `sha` (`git show`), not from the working tree: what is released is
    /// what was checked, whatever lies around.
    ///
    /// # Errors
    /// [`Stop::Halt`] `no-profile` when the commit has no such file, `no-required` when it lists no run (a chain without
    /// required runs would call anything green); [`Stop::Red`] when it is damaged.
    pub fn load(ctx: &Ctx, sha: &str) -> Result<Profile, Stop> {
        let spec = format!("{sha}:.fs/release.toml");
        let o = git::raw(ctx, &ctx.target.repo_dir, &["show", &spec])?;
        if !o.ok() {
            return Err(Stop::halt(
                "no-profile",
                format!(
                    "{} in the commit with required = [\"check\", \"lint\"]",
                    ".fs/release.toml"
                ),
            ));
        }
        let p: Profile = toml::from_str(&o.stdout)
            .map_err(|e| Stop::red(format!(".fs/release.toml at {sha}: {e}")))?;
        if p.required.is_empty() {
            return Err(Stop::halt(
                "no-required",
                "at least one required run in .fs/release.toml (empty list)",
            ));
        }
        p.check_families()?;
        Ok(p)
    }
}
