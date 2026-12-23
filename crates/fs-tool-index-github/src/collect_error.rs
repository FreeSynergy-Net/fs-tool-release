//! Pattern: Value object (the two reasons a collection of the releases stops: could not ask, or an answer that is red).

/// Why a collection stopped: GitHub could not be asked (a failed `gh` call: exit code, rate limit, network), or GitHub answered and the answer is
/// an alarm or has the wrong shape (an empty org listing, no releases at all, a missing field): that is RED, never "the night does not count".
#[derive(Debug, PartialEq, Eq)]
pub enum CollectError {
    /// A `gh` call failed.
    CouldNotAsk(String),
    /// An answer that is an alarm or has a wrong shape.
    Red(String),
}

impl From<String> for CollectError {
    fn from(why: String) -> Self {
        Self::Red(why)
    }
}

impl From<&str> for CollectError {
    fn from(why: &str) -> Self {
        Self::Red(why.to_string())
    }
}

impl std::fmt::Display for CollectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CouldNotAsk(why) | Self::Red(why) => f.write_str(why),
        }
    }
}
