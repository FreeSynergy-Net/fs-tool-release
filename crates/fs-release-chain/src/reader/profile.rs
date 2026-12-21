//! The settings profile `github-reader`: every number of the reader, read from data.
//!
//! Pattern: Value Object (parsed once at the edge from the shipped TOML; a number that is missing or not a number is an error, never a silent default).

use serde::Deserialize;

/// The shipped default profile.
pub const DEFAULT_TOML: &str = include_str!("../../data/github-reader.toml");

/// The numbers of the reader.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ReaderProfile {
    pub name: String,
    pub floor: u32,
    #[serde(rename = "cache-seconds-running")]
    pub cache_running: u64,
    #[serde(rename = "cache-seconds-finished")]
    pub cache_finished: u64,
    #[serde(rename = "cache-seconds-other")]
    pub cache_other: u64,
    #[serde(rename = "wait-interval-seconds")]
    pub wait_interval: u64,
    #[serde(rename = "backoff-factor-percent")]
    pub backoff_percent: u64,
    #[serde(rename = "backoff-max-seconds")]
    pub backoff_max: u64,
    #[serde(rename = "per-session-per-hour")]
    pub per_session_per_hour: u32,
    #[serde(rename = "lock-seconds")]
    pub lock_seconds: u64,
    #[serde(rename = "follower-poll-seconds")]
    pub follower_poll: u64,
}

impl ReaderProfile {
    /// The shipped default.
    ///
    /// # Panics
    /// Never in a shipped build: a test parses the same text.
    #[must_use]
    pub fn standard() -> ReaderProfile {
        Self::parse(DEFAULT_TOML).expect("the shipped profile parses")
    }

    /// # Errors
    /// A text naming the problem when `text` is not a profile.
    pub fn parse(text: &str) -> Result<ReaderProfile, String> {
        toml::from_str(text).map_err(|e| format!("github-reader profile: {e}"))
    }
}
