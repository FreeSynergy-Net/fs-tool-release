//! Pattern: Facade (the stand-in of `fs-ci package` for the first program: a repo folder in, an unsigned rpm out, through the same spec check and the same rpm node as the generator will call).
//!
//! A1 ruling 1.1.2027 (step A7): a small test binary in the tool may call the SAME `PackageSpec` checks and the SAME `fs-format-rpm` functions as `fs-ci package`; it is only another
//! entry point, with no packaging logic of its own. A card deletes this crate in the head where `fs-ci package` lands.

pub mod cli;
mod files;
mod make;

pub use make::{package, Made};
