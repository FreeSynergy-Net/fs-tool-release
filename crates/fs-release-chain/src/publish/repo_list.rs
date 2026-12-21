//! Pattern: Value Object – the list of repos of the channel (the lines of the list file of the Repository): the WHOLE list, never a part.

use super::RepoName;

/// The repos of the list, in file order, each once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoList(Vec<RepoName>);

impl RepoList {
    /// The names of the lines; comment lines (`#`) and blank lines are ignored, a repeated name counts once.
    ///
    /// # Errors
    /// The first line that is no repo name, unchanged.
    pub fn parse(text: &str) -> Result<RepoList, String> {
        let mut names: Vec<RepoName> = Vec::new();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let name = RepoName::parse(line)?;
            if !names.contains(&name) {
                names.push(name);
            }
        }
        Ok(RepoList(names))
    }

    /// The names.
    #[must_use]
    pub fn names(&self) -> &[RepoName] {
        &self.0
    }

    /// How many repos.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// True when the list has no repo.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The names separated by one space: the value of the workflow input `repos`.
    #[must_use]
    pub fn joined(&self) -> String {
        self.0
            .iter()
            .map(RepoName::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }
}
