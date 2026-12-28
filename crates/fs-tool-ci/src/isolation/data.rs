//! Pattern: Value object (the data file of the isolation lint: which crates are frontend crates).

use serde::Deserialize;

/// The list as shipped with this build.
const SHIPPED: &str = include_str!("../../../../data/frontend-isolation.toml");

/// The data file.
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    /// Frontend crates by exact name.
    pub crates: Vec<String>,
    /// Frontend crates by name prefix.
    pub prefixes: Vec<String>,
}

impl Data {
    /// The list of this build.
    ///
    /// # Errors
    /// The data file does not parse.
    pub fn shipped() -> Result<Self, String> {
        toml::from_str(SHIPPED).map_err(|e| format!("data/frontend-isolation.toml: {e}"))
    }

    /// True when `name` is a frontend crate.
    #[must_use]
    pub fn is_frontend(&self, name: &str) -> bool {
        self.crates.iter().any(|c| c == name)
            || self.prefixes.iter().any(|p| name.starts_with(p.as_str()))
    }
}
