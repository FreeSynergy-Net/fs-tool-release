//! Pattern: Specification (a list that may only get stricter than its Memento, the list of `origin/main`).

/// Why a list is looser than its base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loosening(pub String);

/// Pattern: Specification – a list that may only get stricter than its Memento (the list of `origin/main`).
pub trait Ratchet {
    /// Every way in which `self` is looser than `base`.
    fn loosened_since(&self, base: &Self) -> Vec<Loosening>;

    /// What changed and is allowed, but should be seen at landing.
    fn notes_since(&self, _base: &Self) -> Vec<String> {
        Vec::new()
    }
}
