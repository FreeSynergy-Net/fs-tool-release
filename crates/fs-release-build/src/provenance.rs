//! Pattern: Strategy – one object per proof that goes with an artifact (SBOM, checksum list, attestation).

use std::path::{Path, PathBuf};

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::Cell;
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::Runner;

use crate::bench::Bench;

/// Makes one kind of proof for the package file of a cell and puts it into [`Bench::proofs`].
pub trait Provenance: Keyed + Send + Sync {
    /// Makes the proof files.
    ///
    /// # Errors
    /// A [`Stop`]: red when the proof cannot be made.
    fn produce(
        &self,
        file: &Path,
        cell: &Cell,
        bench: &Bench,
        sys: &dyn Runner,
    ) -> Result<Vec<PathBuf>, Stop>;
}
