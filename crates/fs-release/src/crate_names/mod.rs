//! Pattern: Specification (module list of the gate `crate-names`: a crate name carries the keyword of its sort, a bare `fs-<name>` is only for a program repo, and an OLD crate name of the name wave is not used again; the old stock is a baseline that may only shrink).
//!
//! `fs-release check-crate-names [DIR] --repo <name>` is the gate; `--write-baseline` regenerates the lines of that repo, `--list-ratchet` checks the
//! baseline against `origin/main`. The keywords, the exempt foreign crates, the frozen repos, the retired names and the baseline are DATA files in `data/`.

mod data;
mod run;
mod scan;
#[cfg(test)]
mod tests_crate_names;

pub use data::{Data, Entry};
pub use run::{check, compare_lists, run, CrateNamesArgs, Report};
pub use scan::{manifests, Manifest};
