//! Pattern: Value object (a refusal of the make step: a reason code and where it happened, never a value of a record).

use std::fmt;

/// Why the make step wrote nothing: one reason code of [`crate::limits::reason`] and the place (a kind, a field, a key, a count).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakeError {
    reason: &'static str,
    detail: String,
}

impl MakeError {
    /// A refusal with `reason` (a code of [`crate::limits::reason`]) at `detail`.
    #[must_use]
    pub fn new(reason: &'static str, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }

    /// The reason code.
    #[must_use]
    pub fn reason(&self) -> &'static str {
        self.reason
    }

    /// Where it happened.
    #[must_use]
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl fmt::Display for MakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.reason, self.detail)
    }
}

impl std::error::Error for MakeError {}
