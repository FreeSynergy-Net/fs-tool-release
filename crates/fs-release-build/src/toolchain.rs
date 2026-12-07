//! Pattern: Strategy – one object per toolchain (`linux-gnu`, `windows-msvc`, `macos`, `ios`, `android`, `redox`).

use std::path::{Path, PathBuf};

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::Arch;
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::Runner;

/// What is to be compiled.
#[derive(Debug, Clone)]
pub struct CompileJob<'a> {
    /// The checkout of the package's repository at the release tag.
    pub checkout: &'a Path,
    /// The architecture.
    pub arch: &'a Arch,
    /// The cargo packages to build (`-p`); several for a bundled cell.
    pub packages: &'a [String],
    /// Where the results go.
    pub out: &'a Path,
}

/// Compiles Rust code for one system. It knows the compiler target, the machine it has to run on and how the
/// catalog's standard names the platform; it knows nothing about package formats.
pub trait Toolchain: Keyed + Send + Sync {
    /// The Rust target triple for an architecture (`x86_64-unknown-linux-gnu`); `None` when the toolchain does not
    /// serve the architecture.
    fn rust_target(&self, arch: &Arch) -> Option<String>;

    /// The platform as the catalog's standard writes it (`AppStream`: `x86_64-linux-gnu`); `None` as above.
    fn platform(&self, arch: &Arch) -> Option<String>;

    /// The kind of machine a build needs (the label of the CI runner: `ubuntu-24.04`, `windows-2025`, `macos-15`).
    /// The plan writes it into the matrix; the CI file never chooses a machine itself.
    fn host(&self, arch: &Arch) -> String;

    /// The id of the link mode this system demands (`separate`, or `bundled` where everything has to be one process).
    fn link(&self) -> &str;

    /// Compiles and returns the built files (binaries or libraries).
    ///
    /// # Errors
    /// A [`Stop`]: red when the compiler fails, halt when a tool is missing on the machine.
    fn compile(&self, job: &CompileJob<'_>, sys: &dyn Runner) -> Result<Vec<PathBuf>, Stop>;
}
