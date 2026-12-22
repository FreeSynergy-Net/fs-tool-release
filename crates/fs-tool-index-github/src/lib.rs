//! Pattern: Adapter (GitHub behind the traits of the generator: the only crate of the index tool that starts a process).
//!
//! STATE (R2 step 2, head e1): the bounded download that hashes ONCE (N17) and the `gh` runner. The attestation and the release objects follow in
//! the heads e3 and e4; nothing here is wired into a command.

mod capped;
mod download;
mod gh;

pub use capped::{copy_capped, Capped};
pub use download::{Downloaded, Downloads, GhDownloader, MAX_CRATE_BYTES};
pub use gh::{Gh, GhRefusal};
