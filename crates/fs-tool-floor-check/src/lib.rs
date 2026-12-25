//! `fs-floor-check`: gate `floor`. No repo depends on a version of one of our crates below its security floor.
//!
//! The floor is the data file `data/security-floor.toml` of the tool repo: one row per crate with the lowest good version (`first_good`). The gate reads
//! the `Cargo.lock` of a repo (every `[[package]]`, so an older line like 0.9.x counts too) and every `Cargo.toml` (the LOWEST version a requirement admits:
//! raising only the lock would not stop the next fresh resolve). A path or git dependency without a version is judged by nothing here.
//!
//! The data is read from the PINNED release of the tool by callers, never from the head under test; with `--pinned` the new file may only grow (shrink-never).
//! Threat model: it stops MISTAKES (a stale minimum, a stale lock). It reads no network and does not follow a dependency into its own manifest.
//!
//! Pattern: Pipes and Filters (data file -> lock and manifests -> findings -> report).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

pub mod floor;
pub mod run;
pub mod scan;

pub use run::{check, Report};
