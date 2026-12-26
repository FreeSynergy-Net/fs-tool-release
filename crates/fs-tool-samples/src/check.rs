//! Pattern: Specification (is the shipped `samples.toml` the product of the make step? byte-equal, or the first line that differs).
//!
//! The same idea as the drift check of the blueprint tool (generate in memory, compare, name the place). That one compares a list of
//! artifacts of a blueprint through its repo view and is not a small library of its own, so this crate keeps the smallest local version;
//! a shared helper for both is a card.

use crate::{make, MakeError, MakeInput};

/// The answer of the drift check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drift {
    /// The file is byte-equal to what the make step writes.
    Same,
    /// There is no file, but the make step writes one.
    Missing,
    /// The file differs; `line` (from 1) is the first line that differs, `wanted` what the make step writes there, `found` what the file has
    /// (empty past the end).
    Changed {
        /// The first line that differs, counted from 1.
        line: usize,
        /// The line the make step writes.
        wanted: String,
        /// The line the file has.
        found: String,
    },
}

/// Compares the text of the file (`None`: no file) with the text the make step wrote.
#[must_use]
pub fn compare(existing: Option<&str>, made: &str) -> Drift {
    let Some(existing) = existing else {
        return Drift::Missing;
    };
    if existing == made {
        return Drift::Same;
    }
    let mut wanted = made.split('\n');
    let mut found = existing.split('\n');
    let mut line = 1;
    loop {
        match (wanted.next(), found.next()) {
            (Some(w), Some(f)) if w == f => line += 1,
            (w, f) => {
                return Drift::Changed {
                    line,
                    wanted: w.unwrap_or_default().to_owned(),
                    found: f.unwrap_or_default().to_owned(),
                };
            }
        }
    }
}

/// The drift of the file text `existing` (`None`: no file) against what [`make`] writes for `input`.
///
/// # Errors
/// What [`make`] refuses.
pub fn check(existing: Option<&str>, input: &MakeInput<'_>) -> Result<Drift, MakeError> {
    Ok(compare(existing, &make(input)?))
}
