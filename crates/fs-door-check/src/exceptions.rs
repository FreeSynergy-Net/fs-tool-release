//! The exception list (`configs/doors/allow.toml`): the only place that lets a use through.
//!
//! Pattern: Value Object - the typed exception list.

use std::path::Path;

use serde::Deserialize;

/// Pattern: Value Object - a crate that holds a connection (OM-16): its uses of the named paths are its job, in any number.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Holder {
    /// Repo.
    pub repo: String,
    /// Package.
    pub package: String,
    /// The paths.
    pub paths: Vec<String>,
    /// Why.
    pub reason: String,
}

/// Pattern: Value Object - a counted exception: so many uses of one path in one file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Counted {
    /// Repo.
    pub repo: String,
    /// File, relative to the workspace root.
    pub file: String,
    /// The path.
    pub path: String,
    /// How many uses.
    pub count: usize,
    /// Why.
    pub reason: String,
    /// Set only in `[[open]]`: the work that removes the use.
    #[serde(default)]
    pub removed_by: String,
}

/// Pattern: Value Object - a listed path that older versions of its crate do not have.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pending {
    /// The path.
    pub path: String,
    /// Tolerated only while the resolved version of the crate is lower than this; from this version on it is RED again.
    pub below: cargo_metadata::semver::Version,
    /// What brings it.
    pub until: String,
}

/// Pattern: Value Object - the whole list.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Exceptions {
    /// Connection holders.
    #[serde(default)]
    pub holder: Vec<Holder>,
    /// Lasting exceptions.
    #[serde(default)]
    pub allow: Vec<Counted>,
    /// Known open sites, each with the work that removes it.
    #[serde(default)]
    pub open: Vec<Counted>,
    /// Paths not in the code yet.
    #[serde(default)]
    pub not_yet: Vec<Pending>,
}

impl Exceptions {
    /// Reads and checks the list.
    ///
    /// # Errors
    /// Unreadable, an unknown key, an entry without reason, an open entry without `removed-by`.
    pub fn read(file: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let list: Self = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let no_reason = list
            .allow
            .iter()
            .chain(&list.open)
            .any(|c| c.reason.trim().is_empty())
            || list.holder.iter().any(|h| h.reason.trim().is_empty());
        if no_reason || list.open.iter().any(|c| c.removed_by.trim().is_empty()) {
            return Err(format!(
                "{}: every entry needs a reason, every [[open]] a removed-by",
                file.display()
            ));
        }
        Ok(list)
    }
}
