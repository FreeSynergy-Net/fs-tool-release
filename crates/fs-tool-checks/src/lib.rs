//! `fs-tool-checks`: the protected checks of the release and land path, as plain functions with fixed names.
//!
//! A workflow text is written by the repo it governs, so a check that protects OTHERS must not be removable by that text (cut build-land-release, section 4).
//! The checks therefore live here as compiled functions. This crate holds three things and nothing else:
//! 1. the CLOSED list of check names ([`NAMES`]; one function per name, a name is added together with its function),
//! 2. the add-only list of the checks each KIND of flow must call (`data/required-checks.toml`, read by [`Required`]),
//! 3. the checks themselves, one module each ([`tracked_lock`] first; the land checks of the land module follow).
//!
//! The `ProtectedChecks` port of the workflow runner is implemented later, at the composition root of the tool (ruling of the advisors); until then the shell
//! decides and these functions run beside it (shadow) until five equal runs and a row.
//!
//! Pattern: Specification (every check is a pure yes/no with a named refusal) + Registry (the closed name list and the required list).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

pub mod land;
mod required;
pub mod tracked_lock;

pub use required::{Required, RequiredError};

/// The closed list of check names. A name that is not here is no check; each name has exactly one function in this crate.
pub const NAMES: &[&str] = &[tracked_lock::NAME, land::carry_proof::NAME];

/// A check refused: which check and why, in one sentence a person can act on.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The name of the check (one of [`NAMES`]).
    pub check: &'static str,
    /// What is wrong and what to do.
    pub reason: String,
}
