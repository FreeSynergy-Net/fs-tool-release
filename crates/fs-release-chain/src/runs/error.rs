//! Pattern: Value object – a failure of the run commands as a word key plus arguments; the sentence is made from the words
//! file at the edge (`say`), so no readable text stands in code.

use crate::status::words::Words;

/// A word key of `data/build-status-words.toml` and its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunError {
    key: &'static str,
    args: Vec<String>,
}

impl RunError {
    #[must_use]
    pub fn new(key: &'static str, args: &[&str]) -> RunError {
        RunError {
            key,
            args: args.iter().map(|a| (*a).to_string()).collect(),
        }
    }

    /// The word key, for tests and logs.
    #[must_use]
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// The sentence in the language of `words`.
    #[must_use]
    pub fn say(&self, words: &Words) -> String {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        words.fill(self.key, &args)
    }
}
