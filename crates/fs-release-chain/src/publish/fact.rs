//! Pattern: Value Object – a fact read from GitHub: yes, no or unknown; unknown is never turned into no.

/// One answer to a question about the state of the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact {
    /// It holds; the text says where to look (e.g. a run URL), may be empty.
    Yes(String),
    /// It does not hold.
    No,
    /// The read failed or the answer cannot be told; the text says why.
    Unknown(String),
}
