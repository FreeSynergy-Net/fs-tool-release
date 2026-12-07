//! Pattern: Value object (composite of strategies) – a target id resolved into its three objects and its key name.

use fs_kernel_catalogs::software::TargetId;
use fs_kernel_signing::{KeyRef, SignatureKind};

use crate::link::LinkMode;
use crate::packager::Packager;
use crate::toolchain::Toolchain;

/// One resolved target: toolchain × architecture × packager, with the link mode and the NAME of the signing key.
/// It carries the kind of signature (from the packager) and a key reference, never a key.
pub struct Target<'r> {
    /// The id.
    pub id: TargetId,
    /// The toolchain object.
    pub toolchain: &'r dyn Toolchain,
    /// The packager object.
    pub packager: &'r dyn Packager,
    /// The link mode object (the packager's when it demands one, else the toolchain's).
    pub link: &'r dyn LinkMode,
    /// The key for the packager's signature kind; `None` when the kind is "none" or no key is configured yet
    /// (the artifact is then recorded as unsigned and shown so).
    pub key: Option<KeyRef>,
}

/// Why a target id cannot be used. Each is a finding of the plan, never a panic and never a silent skip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetError {
    /// No toolchain object with this id.
    UnknownToolchain(String),
    /// No packager object with this id.
    UnknownPackager(String),
    /// No link mode object with this id.
    UnknownLink(String),
    /// The toolchain does not serve the architecture.
    ArchNotServed(String),
    /// The packager does not accept the toolchain.
    NotAccepted(String),
}

/// Which key signs what: configuration, not code. A community with its own keys ships its own key book (a file it
/// edits) and touches no type. One Apple identity for `dmg` and `ipa` is one line here: the kind `apple-codesign`
/// maps to one key name.
pub trait KeyBook: Send + Sync {
    /// The key name for a signature kind, for one target (most configurations ignore the target).
    fn key(&self, kind: &SignatureKind, target: &TargetId) -> Option<KeyRef>;
}
