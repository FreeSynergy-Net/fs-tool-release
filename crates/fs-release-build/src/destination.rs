//! Pattern: Strategy – one object per place artifacts are published to (a release page, a registry, a store, a mirror).

use std::path::Path;

use fs_kernel_catalogs::registry::Keyed;
use fs_kernel_catalogs::software::{Cell, Mirror, MirrorState, TargetId};
use fs_release_chain::outcome::Stop;
use fs_release_chain::sys::Runner;
use fs_kernel_signing::Digest;

/// Publishes a file and says where it is. An artifact may go to several destinations (mirrors); a destination with a
/// review answers "pending" first. Attestations a destination offers (e.g. a build provenance of the hoster) are made
/// by this object too; they belong to the destination, not to the target.
pub trait Destination: Keyed + Send + Sync {
    /// Does this destination take artifacts of that target? Every destination that says yes gets a copy.
    fn accepts(&self, target: &TargetId) -> bool;

    /// Publishes the file, or finds it published (same name, same hash) and reports that. Returns the address and the state.
    ///
    /// # Errors
    /// A [`Stop`]: red when a file with the same name and ANOTHER hash is there, or the upload fails; halt when
    /// somebody has to act (no access, a form to fill in).
    fn publish(
        &self,
        file: &Path,
        digest: &Digest,
        cell: &Cell,
        sys: &dyn Runner,
    ) -> Result<Mirror, Stop>;

    /// Asks where a pending copy stands now.
    ///
    /// # Errors
    /// A [`Stop`]: red when the destination cannot be asked.
    fn status(&self, mirror: &Mirror, sys: &dyn Runner) -> Result<MirrorState, Stop>;
}
