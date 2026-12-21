//! Pattern: none (module list of `fs-bin-build`).
//!
//! The rows are DATA (`configs/bin-build/platforms.toml`); [`rows`] reads them, [`plan`] picks the builds of one row: one
//! `cargo build -p <crate> --bins` per binary crate, default features only. Planning is pure (no process), so it has tests; `main.rs` runs the plan.

mod plan;
mod rows;

pub use plan::{plan, Build, Plan};
pub use rows::{rows, Platform, Skip};
