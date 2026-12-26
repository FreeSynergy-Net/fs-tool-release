//! Pattern: Command (the levels gate of the new core: a direct dependency edge never skips a layer, and a crate never re-exports a crate of another layer).
//!
//! `fs-ci check-levels --repo <name> [--dir <checkout>]` reads the layers of `data/repo-graph.toml` and its own list `data/levels.toml` (the foundation crates, the
//! declared composition roots and the old stock that only shrinks). Information level until the owners have decided the exceptions; then `red` by the ratchet.
//! The rules live in `scan` (what a checkout says), `data` (what the list allows) and `run` (the report).

mod data;
mod reexport;
mod run;
mod scan;

pub use data::{loosened, Data, Kind, Stock};
pub use reexport::{local_aliases, reexported_crates, resolve_crate};
pub use run::{judge, run, LevelsArgs};
pub use scan::{findings, Finding};
