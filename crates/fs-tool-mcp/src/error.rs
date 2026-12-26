//! Why a call is refused, with a stable code and a readable text.
//!
//! Pattern: Value Object.

use std::fmt;

/// A refusal of a tool call or of the start-up files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpError {
    /// The stable code.
    pub code: &'static str,
    /// What is wrong, for the reader.
    pub message: String,
}

impl McpError {
    /// A refusal with a code and a text.
    #[must_use]
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for McpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for McpError {}
