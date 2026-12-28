//! Pattern: Command (the R5/R6 count of the OLD crate index URL over the LIVE state of every repo of the org: the condition for deleting the old index).
//!
//! `fs-ci old-url-count --repos <file> --old <URL>`: the repo file and the org listing are read and checked exactly as `retired-count` does (every non-archived
//! `fs-*` repo of the org needs a line, every line must be a repo of the listing, the origin of the checkout must be the repo). For every repo the command fetches
//! `origin main` and reads every tracked `Cargo.lock` FROM `origin/main` (never a work tree), counting the `source` lines of the old address (the spellings of
//! `fs_tool_sys::registry_switch::count_old_lines`). It never writes. Anything it could not look at is red, never 0.

mod run;

pub use run::{run, OldUrlCountArgs};

#[cfg(test)]
mod tests;
