//! Pattern: Value object over a data set – the kind of a run is the name of a `build*` workflow file; the set of kinds is
//! read from the workflow directory, never listed in code.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::runs::RunError;

/// The workflow names that count as kinds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KindSet {
    words: BTreeSet<String>,
}

impl KindSet {
    /// Every `workflows/<name>.toml` (or `.yaml`, for a flow that has not moved yet) whose name starts with `prefix`.
    ///
    /// # Errors
    /// `err.io` when the directory cannot be read.
    pub fn read(dir: &Path, prefix: &str) -> Result<KindSet, RunError> {
        let entries = fs::read_dir(dir)
            .map_err(|e| RunError::new("err.io", &[&dir.display().to_string(), &e.to_string()]))?;
        let words = entries
            .filter_map(Result::ok)
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                name.strip_suffix(".toml")
                    .or_else(|| name.strip_suffix(".yaml"))
                    .map(str::to_string)
            })
            .filter(|n| n.starts_with(prefix))
            .collect();
        Ok(KindSet { words })
    }

    #[must_use]
    pub fn from_words<'a>(words: impl IntoIterator<Item = &'a str>) -> KindSet {
        KindSet {
            words: words.into_iter().map(str::to_string).collect(),
        }
    }

    /// The kinds, sorted, for a sentence.
    #[must_use]
    pub fn listing(&self) -> String {
        self.words.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

/// One kind of run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunKind(String);

impl RunKind {
    /// # Errors
    /// `err.kind` (with the list of kinds) when `word` is not in the set.
    pub fn parse(word: &str, kinds: &KindSet) -> Result<RunKind, RunError> {
        if kinds.words.contains(word) {
            Ok(RunKind(word.to_string()))
        } else {
            Err(RunError::new("err.kind", &[word, &kinds.listing()]))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{KindSet, RunKind};

    #[test]
    fn only_listed_words_are_kinds() {
        let kinds = KindSet::from_words(["build", "build-module"]);
        assert!(RunKind::parse("build-module", &kinds).is_ok());
        assert!(RunKind::parse("review", &kinds).is_err());
    }
}
