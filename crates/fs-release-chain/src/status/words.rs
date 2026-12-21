//! Pattern: Value object – the sentences of the status output, one table per language in a data file
//! (`data/build-status-words.toml`); a missing key shows as itself, so a gap is visible and never silent.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// The language that is used when the asked one has no table.
const FALLBACK: &str = "en";

/// The sentences of one language.
#[derive(Debug, Clone, Default)]
pub struct Words {
    table: BTreeMap<String, String>,
}

impl Words {
    /// Reads the table of `language` (or the fallback language) from the words file.
    ///
    /// # Errors
    /// A sentence when the file cannot be read or has no table for the language and no fallback.
    pub fn load(path: &Path, language: &str) -> Result<Words, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Words::parse(&text, language).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// As [`Words::load`], from text.
    ///
    /// # Errors
    /// A sentence when the text is not TOML or has no table for the language and no fallback.
    pub fn parse(text: &str, language: &str) -> Result<Words, String> {
        let mut all: BTreeMap<String, BTreeMap<String, String>> =
            toml::from_str(text).map_err(|e| e.to_string())?;
        let table = all
            .remove(language)
            .or_else(|| all.remove(FALLBACK))
            .ok_or_else(|| format!("no [{language}] table and no [{FALLBACK}] table"))?;
        Ok(Words { table })
    }

    /// The sentence of `key`; `{0}`, `{1}` … become the arguments.
    #[must_use]
    pub fn fill(&self, key: &str, args: &[&str]) -> String {
        let mut text = self
            .table
            .get(key)
            .cloned()
            .unwrap_or_else(|| format!("<{key}>"));
        for (at, arg) in args.iter().enumerate() {
            text = text.replace(&format!("{{{at}}}"), arg);
        }
        text
    }
}
