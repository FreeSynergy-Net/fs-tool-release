//! Pattern: Value object – one acknowledged commit (`<sha>=<reason>`): somebody names, on purpose and with a reason, a commit
//! that no verdict row covers. Checked where it is made (parse, do not validate).

/// Fewer hex digits than this do not name a commit.
const SHORTEST: usize = 7;

/// A commit acknowledged by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ack {
    sha: String,
    reason: String,
}

impl Ack {
    /// Reads `<7 to 40 hex>=<reason>`.
    ///
    /// # Errors
    /// A sentence when the sha is too short or not hex, or the reason is empty.
    pub fn parse(text: &str) -> Result<Ack, String> {
        let form = || format!("--ack {text}: use <sha of at least {SHORTEST} hex>=<reason>");
        let (sha, reason) = text.split_once('=').ok_or_else(form)?;
        // One token: the records are `key=value` words on one line, a reason must not be able to write another key.
        let reason = reason
            .replace(['=', ';'], "-")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("_");
        let hex = sha.bytes().all(|b| b.is_ascii_hexdigit());
        if !(SHORTEST..=40).contains(&sha.len()) || !hex || reason.is_empty() {
            return Err(form());
        }
        Ok(Ack {
            sha: sha.to_ascii_lowercase(),
            reason,
        })
    }

    /// True when this acknowledgement names `commit`.
    #[must_use]
    pub fn names(&self, commit: &str) -> bool {
        commit.starts_with(&self.sha)
    }

    /// The text every record carries.
    #[must_use]
    pub fn line(&self, commit: &str) -> String {
        format!(
            "{}={}",
            commit.get(..SHORTEST).unwrap_or(commit),
            self.reason
        )
    }
}
