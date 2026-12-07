//! Pattern: Strategy – one object per package format (`tar-gz`, `deb`, `rpm`, `msi`, `dmg`, `ipa` ...), each a thin
//! adapter over the existing crate for that format.

use std::path::{Path, PathBuf};

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::{Cell, ToolchainId};
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::Runner;
use fs_kernel_signing::SignatureKind;

use crate::work::Payload;

/// Packs a payload into ONE file of one format, and proves the file works. The packager declares what it accepts and
/// what it needs; nobody else decides that for it.
pub trait Packager: Keyed + Send + Sync {
    /// Does this format make sense for files of that toolchain? (`deb`: `linux-gnu`; `dmg`: `macos`.)
    fn accepts(&self, toolchain: &ToolchainId) -> bool;

    /// The kind of signature the format needs ([`SignatureKind::NONE`] when it has none of its own).
    fn signature(&self) -> SignatureKind;

    /// A link mode the FORMAT demands, by id; `None` when it takes the toolchain's.
    fn link(&self) -> Option<&str> {
        None
    }

    /// The file name of a cell, following the format's own convention (`fs-tasks_0.0.12-1_amd64.deb`).
    fn file_name(&self, cell: &Cell) -> String;

    /// Packs the payload into `out` and returns the file.
    ///
    /// # Errors
    /// A [`Stop`]: red when packing fails, halt when the packing tool is missing on the machine.
    fn package(
        &self,
        payload: &Payload,
        cell: &Cell,
        out: &Path,
        sys: &dyn Runner,
    ) -> Result<PathBuf, Stop>;

    /// The smoke test of the format: install, start, uninstall, on the machine the build runs on.
    /// Returns a note; `fs_release_chain::task::SKIPPED` plus the reason when this machine cannot run it.
    ///
    /// # Errors
    /// A [`Stop`]: red when one of the three fails.
    fn smoke(&self, file: &Path, cell: &Cell, sys: &dyn Runner) -> Result<String, Stop>;
}
