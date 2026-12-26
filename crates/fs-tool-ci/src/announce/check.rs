//! Pattern: Specification (when a handoff may be announced, and the fixed line).

use std::path::Path;
use std::time::{Duration, SystemTime};

/// Why a handoff may not be announced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// The file is missing or no regular file.
    Missing,
    /// The file is larger than the limit (bytes found).
    TooLarge(u64),
    /// The file was written longer ago than the window.
    Older,
    /// The file claims a time in the future.
    Future,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "the handoff file does not exist"),
            Self::TooLarge(n) => write!(f, "the handoff file is {n} bytes, over the limit"),
            Self::Future => write!(f, "the handoff file is dated in the future"),
            Self::Older => write!(f, "the handoff file was not written within the window"),
        }
    }
}

/// Checks the file: exists, within `max_bytes`, written at most `window` before `now` and not after it.
///
/// # Errors
/// The first failed check, as a [`Refusal`].
pub fn verdict(
    path: &Path,
    max_bytes: u64,
    window: Duration,
    now: SystemTime,
) -> Result<(), Refusal> {
    let meta = std::fs::metadata(path).map_err(|_| Refusal::Missing)?;
    if !meta.is_file() {
        return Err(Refusal::Missing);
    }
    if meta.len() > max_bytes {
        return Err(Refusal::TooLarge(meta.len()));
    }
    let Ok(modified) = meta.modified() else {
        return Err(Refusal::Older);
    };
    match now.duration_since(modified) {
        Err(_) => Err(Refusal::Future),
        Ok(age) if age <= window => Ok(()),
        Ok(_) => Err(Refusal::Older),
    }
}

/// Whether a name may go into the line: not empty, no control character, no line break.
#[must_use]
pub fn name_ok(name: &str) -> bool {
    !name.trim().is_empty() && !name.chars().any(char::is_control)
}

/// The one fixed line.
#[must_use]
pub fn line(name: &str, percent: u64, path: &Path) -> String {
    format!(
        "{name} at {percent} %, handover written {}, ready to clear",
        path.display()
    )
}
