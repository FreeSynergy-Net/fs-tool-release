//! Pattern: none (one helper of `cli`, split out to keep files under 300 lines).

use crate::args::Common;
use std::path::PathBuf;

/// The paths the steps hand to scripts that run with ANOTHER working directory (the identity script runs with the repo as cwd) are made
/// absolute here, once: a relative `--release-dir` or `--chain` used to fail late with "no such file" inside a step.
pub(crate) fn absolute(c: &Common) -> Common {
    let mut c = c.clone();
    let full = |p: &PathBuf| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
    c.release_dir = full(&c.release_dir);
    c.repo_dir = full(&c.repo_dir);
    c.chain = c.chain.as_ref().map(full);
    c
}

/// The commands that land a head and never tag or release: a chain made only of these needs no `--version`.
pub(crate) const NO_VERSION: [&str; 7] = [
    "head-ff",
    "identity",
    "approval",
    "all-green",
    "all-green-main",
    "full-run",
    "merge-ff",
];
