//! Pattern: Strategy + Registry (each architecture rule of CLAUDE.md section 7a is one object behind [`check::Check`];
//! [`registry`] holds the one list; strictness is a stored profile, never a level in code).
//!
//! The gate only reads files: no cargo, no rustc, no process is started on the checkout under inspection.
//! The runner and the command line live in `fs-release` (module `gate`).

pub mod audit;
pub mod check;
pub mod checks;
pub mod contracts;
pub mod finding;
mod frozen;
mod manifest;
pub mod names;
pub mod profile;
pub mod ratchet;
pub mod registry;
pub mod report;
pub mod stock;
pub mod subject;
pub mod syntax;
mod uses;
