//! Pattern: none (module list and re-exports of the build status projection).

pub mod facts;
mod json;
pub mod phase;
pub mod predicates;
mod projection;
mod render;
pub mod run;
pub mod state;
pub mod steps;
pub mod words;

pub use projection::{Line, Status};
