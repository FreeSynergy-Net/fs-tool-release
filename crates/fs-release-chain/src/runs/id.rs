//! Pattern: Value object (parse, don't validate) – the name of a run: lower-case letters, digits and dashes.

use serde::{Deserialize, Serialize};

use crate::runs::RunError;

/// The longest id; a file name must stay short.
const LONGEST: usize = 120;

/// The id of one run; it is also the name of its file in the store.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RunId(String);

impl RunId {
    /// # Errors
    /// `err.run-id` when the text is empty, too long or has a character other than `a-z`, `0-9`, `-`.
    pub fn parse(text: &str) -> Result<RunId, RunError> {
        let ok = !text.is_empty()
            && text.len() <= LONGEST
            && !text.starts_with('-')
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if ok {
            Ok(RunId(text.to_string()))
        } else {
            Err(RunError::new("err.run-id", &[text]))
        }
    }

    /// The id of the run of `branch` in `repo` (name or slug): every other character becomes a dash.
    ///
    /// # Errors
    /// `err.run-id` when nothing is left.
    pub fn of(repo: &str, branch: &str) -> Result<RunId, RunError> {
        let name = repo.rsplit('/').next().unwrap_or(repo);
        let mut text = String::new();
        for c in format!("{name}-{branch}").chars() {
            let c = c.to_ascii_lowercase();
            let keep = c.is_ascii_lowercase() || c.is_ascii_digit();
            if keep {
                text.push(c);
            } else if !text.ends_with('-') {
                text.push('-');
            }
        }
        RunId::parse(text.trim_matches('-'))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RunId {
    type Error = String;

    fn try_from(text: String) -> Result<RunId, String> {
        RunId::parse(&text).map_err(|e| e.key().to_string())
    }
}

impl From<RunId> for String {
    fn from(id: RunId) -> String {
        id.0
    }
}

#[cfg(test)]
mod tests {
    use super::RunId;

    #[test]
    fn rejects_bad_text() {
        for bad in ["", "Upper", "a b", "a/b", "-lead", "ä"] {
            assert!(RunId::parse(bad).is_err(), "{bad}");
        }
        assert!(RunId::parse(&"a".repeat(121)).is_err());
    }

    #[test]
    fn derives_from_repo_and_branch() {
        let id = RunId::of("Org/fs-demo", "unreviewed/Bw3_runs").unwrap();
        assert_eq!(id.as_str(), "fs-demo-unreviewed-bw3-runs");
    }
}
