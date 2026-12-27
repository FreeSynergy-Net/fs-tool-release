//! Pattern: Value object – the types of the wave file (`waves/<name>.toml`). Unknown keys are refused; every word that has a closed list has it here.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The kinds of a counted string (A3-5: every string of the wave, not only `uses:`).
pub const KINDS: [&str; 8] = [
    "uses-pin",
    "cargo-install-git",
    "lock-source",
    "index-line",
    "probe-data",
    "template",
    "gold-file",
    "copied-doc",
];

/// The reasons a repo is not switched; each is COMPUTED by the generator from facts, never chosen by a person.
pub const REASONS: [&str; 3] = ["no-manifest", "legacy-archived", "foreign"];

/// The `[wave]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Meta {
    pub name: String,
    #[serde(rename = "made-at")]
    pub made_at: String,
    #[serde(rename = "tool-sha")]
    pub tool_sha: String,
    pub org: String,
    #[serde(rename = "repos-in-org")]
    pub repos_in_org: u64,
    #[serde(rename = "repos-listed")]
    pub repos_listed: u64,
    /// The wave needs a release freeze (M8): then both dates are required.
    #[serde(default)]
    pub freeze: bool,
    #[serde(default, rename = "freeze-start")]
    pub freeze_start: Option<String>,
    #[serde(default, rename = "freeze-latest-end")]
    pub freeze_latest_end: Option<String>,
    pub rollback: String,
}

/// One counted string. A pattern is a byte literal, matched case-sensitively; `paths` only group the report (the count is over every text blob).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pattern {
    pub name: String,
    pub kind: String,
    pub pattern: String,
    pub paths: Vec<String>,
}

/// Whether a repo of the org is switched in the wave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    Switch,
    NotSwitched,
}

/// One repo of the org.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepoRow {
    pub name: String,
    #[serde(rename = "main-sha")]
    pub main_sha: String,
    pub visibility: String,
    pub archived: bool,
    /// A `Cargo.toml` / a `Cargo.lock` at any depth of main.
    pub manifest: bool,
    pub lock: bool,
    pub state: State,
    #[serde(default)]
    pub reason: Option<String>,
    /// String name -> how often it stands in this repo at `main-sha`; EVERY string has an entry.
    pub counts: BTreeMap<String, u64>,
    /// Binary blobs seen (not read, not red).
    #[serde(default)]
    pub binary: u64,
}

/// The wave file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wave {
    pub wave: Meta,
    #[serde(default)]
    pub string: Vec<Pattern>,
    #[serde(default)]
    pub repo: Vec<RepoRow>,
    /// String name -> the sum over all repos (what the count-0 gate must reach after the wave).
    #[serde(default)]
    pub totals: BTreeMap<String, u64>,
}

/// Reads the text of a wave file.
///
/// # Errors
/// The parser's message when the text is not the shape (also an unknown key).
pub fn parse(text: &str) -> Result<Wave, String> {
    toml::from_str(text).map_err(|e| e.to_string())
}
