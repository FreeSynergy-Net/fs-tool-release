//! Pattern: Value object (parse, don't validate) – the result fact of a child run at exactly one head: the head, green or
//! red, and the entries of an errors file. INTERIM for BW-5, which fills results from the build records.

use serde::{Deserialize, Serialize};

use crate::runs::RunError;

/// A commit id: lower-case hex, 7 to 64 characters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Head(String);

impl Head {
    /// # Errors
    /// `err.head` when the text is no lower-case hex commit id.
    pub fn parse(text: &str) -> Result<Head, RunError> {
        let ok = (7..=64).contains(&text.len())
            && text.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'));
        if ok {
            Ok(Head(text.to_string()))
        } else {
            Err(RunError::new("err.head", &[text]))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a child found at a head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Green,
    Red,
}

/// The result of one child at one head.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetResult {
    head: Head,
    verdict: Verdict,
}

impl TargetResult {
    #[must_use]
    pub fn new(head: Head, verdict: Verdict) -> TargetResult {
        TargetResult { head, verdict }
    }

    #[must_use]
    pub fn head(&self) -> &Head {
        &self.head
    }

    #[must_use]
    pub fn is_green(&self) -> bool {
        self.verdict == Verdict::Green
    }
}

/// One compile or test error: the sort key is crate, file, line, message.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ErrorEntry {
    #[serde(rename = "crate")]
    pub crate_name: String,
    pub file: String,
    pub line: u32,
    pub message: String,
}

#[derive(Deserialize, Serialize)]
struct ErrorsFile {
    #[serde(default)]
    error: Vec<ErrorEntry>,
}

impl ErrorEntry {
    /// The entries of an errors file (a TOML list of `[[error]]` with crate, file, line, message).
    ///
    /// # Errors
    /// `err.errors-file` when the text is not that list.
    pub fn parse_list(text: &str, name: &str) -> Result<Vec<ErrorEntry>, RunError> {
        toml::from_str::<ErrorsFile>(text)
            .map(|f| f.error)
            .map_err(|e| RunError::new("err.errors-file", &[name, &e.to_string()]))
    }

    /// The list as the text of an errors file.
    ///
    /// # Errors
    /// `err.errors-file` when it cannot be written.
    pub fn write_list(list: &[ErrorEntry], name: &str) -> Result<String, RunError> {
        toml::to_string(&ErrorsFile {
            error: list.to_vec(),
        })
        .map_err(|e| RunError::new("err.errors-file", &[name, &e.to_string()]))
    }
}

#[cfg(test)]
mod tests {
    use super::{ErrorEntry, Head};

    #[test]
    fn a_head_is_lower_case_hex() {
        assert!(Head::parse("abc1234").is_ok());
        for bad in ["", "abc", "ABCDEF1", "xyz1234", &"a".repeat(65)] {
            assert!(Head::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_errors_file_round_trips() {
        let text = "[[error]]\ncrate = \"a\"\nfile = \"src/x.rs\"\nline = 3\nmessage = \"m\"\n";
        let list = ErrorEntry::parse_list(text, "f").unwrap();
        assert_eq!(list.len(), 1);
        let back = ErrorEntry::write_list(&list, "f").unwrap();
        assert_eq!(ErrorEntry::parse_list(&back, "f").unwrap(), list);
        assert!(ErrorEntry::parse_list("error = 3", "f").is_err());
    }
}
