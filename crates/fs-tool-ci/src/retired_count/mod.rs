//! Pattern: Command (the count of retired crate names over the LIVE state of every repo: the proof that a pointer folder may be deleted).
//!
//! `fs-ci retired-count --repos <file>`: for every repo of the list the command fetches `origin main`, reads the tracked `Cargo.lock` and `Cargo.toml`
//! files FROM `origin/main` (never a work tree) and counts the uses of an old crate name of `data/retired-crate-names.tsv`: consumers (a dependency or a
//! locked package from a registry) and pointer folders (a package of the repo itself that carries an old name). rc 0 only when the counts are 0 and
//! every repo was readable. A third count, `mentions`, is every other tracked text file of `origin/main` that holds an old `fs-*` name as a whole word
//! (`data/retired-mentions-allowed.tsv` lists the history files that may keep them); rc 0 needs it to be 0 too. Archived repos are listed and left out.

mod args;
pub(crate) mod listing;
mod mentions;
pub(crate) mod run;
mod scan;
mod tally;

pub use args::RetiredCountArgs;
pub use mentions::{looked_for, names_in_line, parse_grep_z, read_mentions, Allowed, Mention};
pub use run::run;
pub use scan::{scan_repo, Hit, HitKind};

#[cfg(test)]
pub(crate) mod tests {
    mod mentions;
    mod part1;
    mod part2;
    pub(crate) mod support;
}
