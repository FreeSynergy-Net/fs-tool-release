//! Pattern: Facade (the data mode of the shared check for a program repo: one library behind one small binary, built from the same tool revision as the workflow that calls it).
//!
//! A program repo holds descriptions only (CLAUDE.md section 4): its root `program.toml` (fsp/1) names the frontend descriptions (fsf/1), and nothing else is code. This crate decides the mode, parses what
//! program.toml names, finds a description it does not name, and checks that every tracked path can be written on Windows.

pub mod cli;
mod files;
mod finding;
pub mod legal_path;
pub mod mode;
pub mod program;

pub use finding::Finding;
pub use mode::Mode;
