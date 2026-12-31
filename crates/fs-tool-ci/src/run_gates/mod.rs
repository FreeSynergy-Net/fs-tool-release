//! Pattern: Command + Chain of Responsibility (the steps of the gate run, each a command object, run in one fixed order); Strategy (`applies`, one decision per step).
//!
//! `fs-ci run-gates [--like-ci|--audit|--no-test] [--library] [--profile check|windows] [--tool-dir DIR] <root>` is the port of the ORCHESTRATION of
//! `scripts/gates.sh` (card G1a of CUT-gate-run-binary-g1): the same steps in the same order with the same conditions, the same `gate <name>: rc=<rc>`
//! and `gates-finding: name|severity|rc|command` lines and the same exit code. A step's command is either the plain process gates.sh runs (fmt,
//! clippy, clippy-windows, msrv, msrv-floor) or a BRIDGE to the old script or shell function with the same arguments and environment; the bridges are
//! data (`data/run-gates-bridges.toml`, counted, it only shrinks). `--shadow` runs the old `gates.sh` and this binary on one checkout and prints every
//! difference as a `shadow-diff:` line; the old rc decides.
//!
//! Rules (the cut CUT-gate-run-binary-g1-2026-12-31.md): R1 a step that cannot start, panics, times out or gives no outcome is red with its own finding line; an unknown
//! profile or root refuses the whole run (rc 2). R2 every skipped step prints `gates-skip: <step>: <reason>`.

mod args;
pub mod bridge;
pub mod checkout;
mod closing;
pub mod diff;
pub mod environment;
pub mod execute;
mod facts;
mod guard;
pub mod plan;
mod plan_late;
pub mod report;
pub mod runner;
pub mod selection;
mod session;
mod shadow;
pub mod step;
pub mod subject;
mod toolchain;

pub use args::{run, RunGatesArgs};
