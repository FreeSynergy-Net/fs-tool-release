//! Pattern: Specification (the class of a head is a pure function of its diff, the data file and the security list; nothing the author says counts).
//!
//! STATE (R-depth step 1): the pure core and its kit rows; the adapter that reads a real `git diff` and the proofs (`rustfmt`, `pins`) come in the
//! next head, the land action does not call it yet. Until it does, every head keeps its advisor row.

mod classify;
mod data;
mod glob;

pub use classify::{classify, Change, Class, Proof, Status, Verdict};
pub use data::{parse, ClassRow, Data, Kind};
