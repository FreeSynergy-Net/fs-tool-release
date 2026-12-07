//! Pattern: Registry (facade over the registries of all axes) – the one place that knows which objects exist.

use fs_kernel_catalogs::registry::Registry;
use fs_kernel_catalogs::software::TargetId;
use fs_kernel_signing::{SignatureKind, Signer};

use crate::destination::Destination;
use crate::link::LinkMode;
use crate::packager::Packager;
use crate::provenance::Provenance;
use crate::target::{KeyBook, Target, TargetError};
use crate::toolchain::Toolchain;
use crate::work::Work;

/// Everything the build workflow can use. "A new target format" = one `packagers.register(..)`; "a new destination" = one
/// `destinations.register(..)`. The binary fills a workshop once at start; later objects can be loaded as plugins into the
/// same registries.
pub struct Workshop {
    /// Toolchains by id.
    pub toolchains: Registry<dyn Toolchain>,
    /// Kinds of work by id.
    pub works: Registry<dyn Work>,
    /// Packagers by id.
    pub packagers: Registry<dyn Packager>,
    /// Link modes by id.
    pub links: Registry<dyn LinkMode>,
    /// Destinations by id.
    pub destinations: Registry<dyn Destination>,
    /// Proofs by id.
    pub provenance: Registry<dyn Provenance>,
    /// Signers, one per signature kind.
    pub signers: Vec<Box<dyn Signer>>,
    /// Which key signs what.
    pub keys: Box<dyn KeyBook>,
}

impl Workshop {
    /// Resolves a target id into its objects and checks that they fit together.
    ///
    /// # Errors
    /// [`TargetError`] names the part that is unknown or does not fit.
    pub fn target(&self, id: &TargetId) -> Result<Target<'_>, TargetError> {
        let text = id.to_string();
        let toolchain = self
            .toolchains
            .get(id.toolchain.as_str())
            .ok_or_else(|| TargetError::UnknownToolchain(text.clone()))?;
        let packager = self
            .packagers
            .get(id.packager.as_str())
            .ok_or_else(|| TargetError::UnknownPackager(text.clone()))?;
        if toolchain.rust_target(&id.arch).is_none() {
            return Err(TargetError::ArchNotServed(text));
        }
        if !packager.accepts(&id.toolchain) {
            return Err(TargetError::NotAccepted(text));
        }
        let link_id = packager.link().unwrap_or_else(|| toolchain.link());
        let link = self
            .links
            .get(link_id)
            .ok_or_else(|| TargetError::UnknownLink(link_id.to_owned()))?;
        let kind = packager.signature();
        let key = if kind.is_none() {
            None
        } else {
            self.keys.key(&kind, id)
        };
        Ok(Target {
            id: id.clone(),
            toolchain,
            packager,
            link,
            key,
        })
    }

    /// The signer for a signature kind.
    #[must_use]
    pub fn signer(&self, kind: &SignatureKind) -> Option<&dyn Signer> {
        self.signers
            .iter()
            .map(Box::as_ref)
            .find(|s| &s.kind() == kind)
    }
}
