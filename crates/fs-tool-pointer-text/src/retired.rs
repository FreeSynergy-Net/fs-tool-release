//! Pattern: Specification (reading `data/retired-crate-names.tsv`: `old<TAB>new<TAB>pointer version (or -)`; the one parser of that file).

use std::collections::BTreeMap;

/// The file name inside the tool's `data/` folder.
pub const RETIRED_FILE: &str = "retired-crate-names.tsv";

/// The old crate names of the name wave, each with the new name.
#[derive(Debug, Clone, Default)]
pub struct RetiredNames(BTreeMap<String, String>);

impl RetiredNames {
    /// Parse the file text.
    ///
    /// # Errors
    /// A line that does not have three tab separated columns.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rows = BTreeMap::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or_default().trim();
            if line.is_empty() {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() != 3 {
                return Err(format!(
                    "{RETIRED_FILE} line {}: need `old<TAB>new<TAB>pointer version (or -)`",
                    n + 1
                ));
            }
            rows.insert(cols[0].to_string(), cols[1].to_string());
        }
        Ok(Self(rows))
    }

    /// Is `name` an old crate name of the wave?
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    /// The rows as (old, new), for the gate that needs the new name too.
    #[must_use]
    pub fn into_rows(self) -> BTreeMap<String, String> {
        self.0
    }
}
