//! Pattern: none (module list and re-exports of the predicates of the status projection).

mod early;
mod gates;
mod ship;
mod spec;

pub use early::{BranchHead, ImpliedByBranch, NoFactSource};
pub use gates::{CiGreen, ReviewRow};
pub use ship::{CatalogTag, Landed, TaggedReleased};
pub use spec::{every, find, Ask, DoneWhen};
