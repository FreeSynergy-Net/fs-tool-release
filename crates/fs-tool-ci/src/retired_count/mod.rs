//! Pattern: Command (the count of retired crate names over the LIVE state of every repo: the proof that a pointer folder may be deleted).
//!
//! `fs-ci retired-count --repos <file>`: for every repo of the list the command fetches `origin main`, reads the tracked `Cargo.lock` and `Cargo.toml`
//! files FROM `origin/main` (never a work tree) and counts the uses of an old crate name of `data/retired-crate-names.tsv`: consumers (a dependency or a
//! locked package from a registry) and pointer folders (a package of the repo itself that carries an old name). rc 0 only when both counts are 0 and
//! every repo was readable. Archived repos are listed and left out.

mod run;
mod scan;

pub use run::{run, RetiredCountArgs};
pub use scan::{scan_repo, Hit, HitKind};

#[cfg(test)]
mod tests {
    mod part1;
    mod part2;
    mod support;
}
