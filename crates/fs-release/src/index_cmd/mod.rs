//! Pattern: Facade (the commands `fs-release index generate` and `fs-release index compare` over the library crates of the index tool).
//!
//! `generate` runs the whole chain once (lists from `origin/main` of the tool checkout, the releases of the org with their attestations, the
//! imported old versions, one joined report) and writes the index files into an EMPTY output folder, or nothing when anything is red.
//! `compare` reports whether two index folders hold the same rows; it is the equality proof of the registry refactor (exit 0 only when every row is
//! equal and at least one row was compared). Nothing here deploys.

mod args;
mod compare_cmd;
mod generate_cmd;

pub use args::{CompareArgs, FetchLocksArgs, GenerateArgs, IndexArgs, VerifyArgs};
pub use compare_cmd::{compare_dirs, Compared};
pub use generate_cmd::{exit_code, run, COULD_NOT_ASK};
