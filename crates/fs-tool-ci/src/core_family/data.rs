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
    /// Repos that may lack a root lock while a dependency names a registry (the list only shrinks).
    pub lock_pending: Vec<String>,
    /// The extra rule of the object kind repos (`fs-object-<kind>`); their prefix is also in `repo_prefixes`, so the job and the old-family deny judge them too.
    pub kind: Kind,
}

/// The rule of the object kind repos (ARCH-core-one-page 3a: a kind sits on the model, not on a host, and not on the old time and id crates).
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Kind {
    /// Repo name prefixes of the kind repos (each one starts with a prefix of `repo_prefixes`).
    pub prefixes: Vec<String>,
    /// Crates a kind repo may not name as a direct dependency (any table, any target, renamed or not).
    pub deny_crates: Vec<String>,
    /// The object model crate and the lowest version a requirement on it may start at.
    pub model_crate: String,
    /// The lowest allowed lower bound of that requirement (`0.9.0`).
    pub model_min: String,
    /// The only crates of the new families (`fs-core-*`, `fs-engine-*`) a kind repo may depend on.
    pub family_allow: Vec<String>,
}

impl Data {
    /// The list of this build.
    ///
    /// # Errors
    /// The text of the parse error, or an empty list (an empty list would deny nothing).
    pub fn shipped() -> Result<Self, String> {
        Self::parse(SHIPPED)
    }

    /// Parses and checks a list.
    ///
    /// # Errors
    /// The text of the parse error, an empty list, a kind prefix that no repo prefix covers, or a minimum that is no version.
    pub fn parse(text: &str) -> Result<Self, String> {
        let d: Self = toml::from_str(text).map_err(|e| format!("core-family.toml: {e}"))?;
        if d.repo_prefixes.is_empty() || d.deny_crate_prefixes.is_empty() {
            return Err("core-family.toml: both lists need at least one prefix".into());
        }
        if d.kind.prefixes.is_empty()
            || d.kind
                .prefixes
                .iter()
                .any(|k| !d.repo_prefixes.iter().any(|p| k.starts_with(p.as_str())))
        {
            return Err("core-family.toml: every kind prefix needs a listed repo prefix (else the job never runs for it)".into());
        }
        if super::kind::version(&d.kind.model_min).is_none() {
            return Err("core-family.toml: kind.model_min is no version".into());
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

    /// Whether the kind rule judges this repo.
    #[must_use]
    pub fn is_kind(&self, repo: &str) -> bool {
        self.kind
            .prefixes
            .iter()
            .any(|p| repo.starts_with(p.as_str()))
    }

    /// Whether this repo is on the list of those whose lock may be pending.
    #[must_use]
    pub fn lock_may_be_pending(&self, repo: &str) -> bool {
        self.lock_pending.iter().any(|r| r == repo)
    }

    pub(super) fn denied(&self, name: &str) -> bool {
        self.deny_crate_prefixes
            .iter()
            .any(|p| name.starts_with(p.as_str()))
    }
}
