//! Pattern: Strategy – the two kinds of work as objects: `compile` (modules, libs, tools) and `package-only`
//! (programs, which are descriptions without code).

use std::path::{Path, PathBuf};

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::{Cell, Declaration, PackageName};
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::Runner;

use crate::bench::Bench;
use crate::target::Target;

/// Everything a work object needs for one cell.
pub struct Job<'a> {
    /// The cell.
    pub cell: &'a Cell,
    /// Its declaration.
    pub declaration: &'a Declaration,
    /// The resolved target.
    pub target: &'a Target<'a>,
    /// The packages that go into the cell (from the target's link mode).
    pub members: &'a [PackageName],
    /// The checkout of the repository at the release tag.
    pub checkout: &'a Path,
    /// The cell's working folder.
    pub bench: &'a Bench,
}

/// The staged files of a cell in the neutral layout every packager reads (`bin/`, `lib/`, `share/` and the manifest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    /// The folder ([`Bench::payload`]).
    pub root: PathBuf,
}

/// Turns a checkout into a payload. `compile` asks the target's toolchain; `package-only` copies descriptions and
/// never starts a compiler.
pub trait Work: Keyed + Send + Sync {
    /// Stages the files of the cell.
    ///
    /// # Errors
    /// A [`Stop`]: red when the build fails or a declared file is missing.
    fn payload(&self, job: &Job<'_>, sys: &dyn Runner) -> Result<Payload, Stop>;

    /// Runs the checks the PACKAGE declares for itself (a module names its tests in its own manifest). The workflow
    /// only has the stage `check`; what is checked is the package's business.
    ///
    /// # Errors
    /// A [`Stop`]: red when a declared check fails.
    fn check(&self, job: &Job<'_>, sys: &dyn Runner) -> Result<String, Stop>;
}
