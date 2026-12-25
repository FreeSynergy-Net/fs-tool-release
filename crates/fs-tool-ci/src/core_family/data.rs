//! Pattern: Value object (the data file of the family gate: which repos it judges and which crate names it denies).

use serde::Deserialize;

/// The list as shipped with this build.
const SHIPPED: &str = include_str!("../../../../data/core-family.toml");

/// The data file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    /// Repo name prefixes the rule applies to.
    pub repo_prefixes: Vec<String>,
    /// Crate name prefixes that may not appear.
    pub deny_crate_prefixes: Vec<String>,
}

impl Data {
    /// The list of this build.
    ///
    /// # Errors
    /// The text of the parse error, or an empty list (an empty list would deny nothing).
    pub fn shipped() -> Result<Self, String> {
        let d: Self = toml::from_str(SHIPPED).map_err(|e| format!("core-family.toml: {e}"))?;
        if d.repo_prefixes.is_empty() || d.deny_crate_prefixes.is_empty() {
            return Err("core-family.toml: both lists need at least one prefix".into());
        }
        Ok(d)
    }

    /// Whether the rule judges this repo.
    #[must_use]
    pub fn applies(&self, repo: &str) -> bool {
        self.repo_prefixes
            .iter()
            .any(|p| repo.starts_with(p.as_str()))
    }

    pub(super) fn denied(&self, name: &str) -> bool {
        self.deny_crate_prefixes
            .iter()
            .any(|p| name.starts_with(p.as_str()))
    }
}
