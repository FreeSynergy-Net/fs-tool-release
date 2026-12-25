//! Pattern: none (module list of `fs-tool-sys`).
//!
//! The small base of the tool that BOTH halves read: program calls and the clock ([`sys`]), the ends of a run ([`outcome`]),
//! the slug and the owners of our repos ([`slug`], [`owner`]), the one reference rule ([`advisors`]). Std only. It depends on
//! neither `fs-release-chain` nor `fs-crate-index` nor an index crate: the CI half of the tool (`fs-ci`) may not (S2).

pub mod advisors;
pub mod outcome;
pub mod owner;
pub mod registry_switch;
pub mod slug;
pub mod sys;
