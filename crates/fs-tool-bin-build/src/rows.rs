//! Pattern: Registry (the platform rows of the data file, read once into objects).

use serde::Deserialize;

/// A crate a platform does not build, with the reason.
#[derive(Debug, Deserialize)]
pub struct Skip {
    #[serde(rename = "crate")]
    pub name: String,
    pub reason: String,
}

/// One platform row.
#[derive(Debug, Deserialize)]
pub struct Platform {
    pub name: String,
    pub os: String,
    pub runner: String,
    #[serde(default)]
    pub skip: Vec<Skip>,
}

#[derive(Deserialize)]
struct Rows {
    platform: Vec<Platform>,
}

/// The rows of a data file.
///
/// # Errors
/// The text is not valid rows.
pub fn rows(text: &str) -> Result<Vec<Platform>, String> {
    toml::from_str::<Rows>(text)
        .map(|r| r.platform)
        .map_err(|e| format!("platform rows: {e}"))
}
