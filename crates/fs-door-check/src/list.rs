//! The central list as this tool needs it: which crates it guards.
//!
//! Pattern: Value Object - the central list.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

/// The path that never resolves: its warning proves that a crate was checked with the central list.
pub const CANARY: &str = "core::fs_doors_canary";

#[derive(Deserialize)]
struct Entry {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct File {
    disallowed_methods: Vec<Entry>,
    #[serde(default)]
    disallowed_fields: Vec<Entry>,
}

/// Pattern: Value Object - the guarded paths of the central `clippy.toml`.
pub struct CentralList {
    /// Methods and fields, without the canary.
    pub paths: BTreeSet<String>,
}

impl CentralList {
    /// Reads the list.
    ///
    /// # Errors
    /// Unreadable, empty or without the canary.
    pub fn read(file: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let parsed: File = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut paths: BTreeSet<String> = parsed
            .disallowed_methods
            .into_iter()
            .chain(parsed.disallowed_fields)
            .map(|e| e.path)
            .collect();
        if !paths.remove(CANARY) || paths.is_empty() {
            return Err(format!(
                "{}: the canary {CANARY} or the entries are missing",
                file.display()
            ));
        }
        Ok(Self { paths })
    }

    /// The package names the list guards (`fs_settings::..` -> `fs-settings`).
    #[must_use]
    pub fn crates(&self) -> BTreeSet<String> {
        self.paths
            .iter()
            .filter_map(|p| p.split("::").next())
            .map(|c| c.replace('_', "-"))
            .collect()
    }
}
