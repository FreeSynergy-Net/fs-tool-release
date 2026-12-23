//! Pattern: Value Object – the profile of the publish command, read from `data/publish.toml` (the code holds no slug, file, sha or number).

use std::path::Path;

use serde::Deserialize;

/// Where the profile lies below the release checkout.
pub const SETTINGS_FILE: &str = "data/publish.toml";

/// The data of `data/publish.toml`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Settings {
    pub repository: String,
    pub workflow: String,
    pub list_file: String,
    #[serde(rename = "ref")]
    pub git_ref: String,
    pub catalog: String,
    pub catalog_workflow: String,
    pub key_ref: String,
    pub deploy: bool,
    pub words_file: String,
    pub runs_per_page: u32,
    pub releases_per_page: u32,
    pub in_flight: Vec<String>,
    pub finished_status: String,
    pub success_conclusion: String,
    pub settle_attempts: u32,
    pub settle_seconds: u64,
}

impl Settings {
    /// Reads and checks the profile.
    ///
    /// # Errors
    /// A sentence when the file cannot be read or parsed or a slug is no slug.
    pub fn load(release_dir: &Path) -> Result<Settings, String> {
        let path = release_dir.join(SETTINGS_FILE);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        Settings::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// As [`Settings::load`], from text.
    ///
    /// # Errors
    /// A sentence when the text is not the profile or a slug is no slug.
    pub fn parse(text: &str) -> Result<Settings, String> {
        let s: Settings = toml::from_str(text).map_err(|e| e.to_string())?;
        fs_tool_sys::slug::validate(&s.repository)?;
        fs_tool_sys::slug::validate(&s.catalog)?;
        Ok(s)
    }

    /// The owner of the Repository (the owner of every repo of the list).
    #[must_use]
    pub fn owner(&self) -> &str {
        self.repository.split('/').next().unwrap_or_default()
    }
}
