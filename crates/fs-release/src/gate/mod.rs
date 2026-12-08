//! Pattern: Strategy + Registry (each architecture rule of CLAUDE.md section 7a is one object behind [`check::Check`], a kind of
//! [`crate::task::Task`]; the one loop `task::run_all` runs the list; strictness is a stored profile, never a level in code).
//!
//! INTERFACES ONLY (package AT-1, CUT-contributor-gate ADDENDUM 3): the bodies come after the interface review.
//! The later bodies use `syn` (source trees, `full` + `visit`) and `cargo_metadata` (members of a repo). rustdoc JSON
//! (`rustdoc-types`, `rustdoc-json`, `public-api`) needs a nightly compiler and a build, so it is not part of these shapes.
//!
//! The first run is report-only over the kernel repos: profile `report` of `data/gate-profiles.toml`.

// Fields are read by the bodies; remove together with the last `todo!()`.
#![allow(dead_code)]

pub mod audit;
pub mod check;
pub mod checks;
pub mod contracts;
pub mod finding;
pub mod names;
pub mod profile;
pub mod registry;
pub mod stock;
pub mod subject;
