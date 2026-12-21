//! Pattern: Value Object – the commit of fs-release the publish reads the public key from: exactly 40 lower-case hex characters.

/// A full commit sha, checked once at the edge (parse, don't validate).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRef(String);

impl KeyRef {
    /// The sha when it is 40 lower-case hex characters.
    ///
    /// # Errors
    /// The given text, unchanged, when it is anything else.
    pub fn parse(text: &str) -> Result<KeyRef, String> {
        let ok = text.len() == 40 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        if ok {
            Ok(KeyRef(text.to_owned()))
        } else {
            Err(text.to_owned())
        }
    }

    /// The sha as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
