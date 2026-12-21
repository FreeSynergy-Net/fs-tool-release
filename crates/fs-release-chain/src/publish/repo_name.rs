//! Pattern: Value Object – the name of one repo of the channel list (`fs-settings`), without owner; letters, digits, `-`, `_`, `.`.

/// One repo name, checked once when the list is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoName(String);

impl RepoName {
    /// The name when it is a plain repo name (starts with a letter or digit, no slash, no space).
    ///
    /// # Errors
    /// The given text, unchanged, when it is not.
    pub fn parse(text: &str) -> Result<RepoName, String> {
        let mut chars = text.chars();
        let starts = chars.next().is_some_and(|c| c.is_ascii_alphanumeric());
        let rest = chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if starts && rest && text.len() <= 100 {
            Ok(RepoName(text.to_owned()))
        } else {
            Err(text.to_owned())
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
