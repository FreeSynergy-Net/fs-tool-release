//! The interim MCP server over the tool chain (stdio, newline-delimited JSON-RPC): `workflow-list`, `workflow-run`, `workflow-status`, `workflow-log`.
//! The workflows it may start are DATA (the allow-list file), never a free command; the push rules stay in the chain it starts, this server adds no right.
//! The door-based MCP replaces this crate with the same four tool names; then this crate is deleted.
//!
//! Pattern: Facade over a run store (one folder per run, state in files), Specification for the checked parameters.

pub mod allow_list;
pub mod error;
pub mod gate;
pub mod ids;
pub mod params;
pub mod protocol;
pub mod runs;
pub mod supervise;
pub mod tools;

pub use error::McpError;
