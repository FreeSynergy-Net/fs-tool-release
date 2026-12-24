//! Pattern: Command (the wasm32 gate: listed packages of this repo must compile for wasm32-unknown-unknown and hold no OS token).
//!
//! `fs-ci wasm-check --repo <name> [--dir <checkout>]` reads `data/wasm-crates.toml`, takes the listed packages of this repo, refuses a name that is no
//! package of the checkout (a renamed crate cannot go green by vanishing), runs `cargo check --locked --target wasm32-unknown-unknown -p <package>` for
//! every listed package that is no exception, scans its sources for OS tokens (rule R7) and prints `wasm: N listed, M exceptions`.
//! rc 0 = green, 1 = a finding, 2 = bad input. A check only: no cross build, no test run.

mod data;
mod run;
mod scan;

pub use data::{Data, Exception, Listed};
pub use run::{run, WasmCheckArgs};
pub use scan::{default_features, open_modules, os_hits};
