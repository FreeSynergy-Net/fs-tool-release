//! Pattern: Value Object (one finding, immutable; prints as `path: rule: message`).

use std::fmt;

/// One refused thing in a program repo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Path relative to the repo root, with `/` (empty for the repo as a whole).
    pub path: String,
    /// Rule word: `mode-unknown`, `format-word`, `program-parse`, `description-missing`, `description-parse`, `description-name`, `description-unnamed`, `path-*`.
    pub rule: &'static str,
    /// What was found.
    pub message: String,
}

impl Finding {
    /// A finding of `rule` at `path`.
    #[must_use]
    pub fn new(path: &str, rule: &'static str, message: impl Into<String>) -> Self {
        Self {
            path: path.to_owned(),
            rule,
            message: message.into(),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = if self.path.is_empty() {
            "."
        } else {
            &self.path
        };
        write!(f, "{place}: {}: {}", self.rule, self.message)
    }
}
