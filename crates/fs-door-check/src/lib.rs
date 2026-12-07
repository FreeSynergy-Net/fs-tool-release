//! `fs-door-check`: gate `doors`. The settings write doors and the run seat of a connection are used only where the central list says so.
//!
//! clippy (`disallowed-methods`, `disallowed-fields`) resolves every use by type; this crate runs it with the ONE central `clippy.toml`, forces the two lints
//! (`--force-warn`, so no `allow`/`expect` in the caller hides a use), and judges the uses against the exception list of fs-release.
//!
//! The same run reads the manifests: a test-only feature (`configs/doors/features.toml`) is switched on only by `[dev-dependencies]`.
//!
//! Threat model: it stops MISTAKES (a new caller below a door, outside the crate that defines the door). It does NOT check the defining crate itself
//! (clippy cannot resolve a path from inside through its re-exports), and it does NOT stop someone who writes code to get around it (own `build.rs`, a foreign macro,
//! code of a platform or `cfg` that this run does not compile, tests, examples, a crate outside the workspace).
//!
//! Pattern: Pipes and Filters (central list -> clippy evidence -> exception list -> report; this file only declares and joins them).

#![deny(missing_docs)]
#![warn(clippy::pedantic)]

mod clippy;
mod exceptions;
mod features;
mod guarded;
mod judge;
mod list;
mod run;
mod switches;

pub use clippy::{Evidence, Use};
pub use exceptions::Exceptions;
pub use features::features;
pub use judge::{judge, Report};
pub use list::CentralList;
pub use run::{check, Options};
