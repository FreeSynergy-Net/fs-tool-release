//! Pattern: Value object – the working folder of ONE cell with a fixed layout; the stages hand over through it.

use std::path::{Path, PathBuf};

/// The folder of one cell. Every stage finds the result of the stage before at a fixed place and first looks whether
/// its own result is there already; so a stopped build goes on where it stopped, and a stage can run in another CI
/// job than the one before (signing in the job that has the secrets).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bench {
    root: PathBuf,
}

impl Bench {
    /// The bench in `root` (one folder per cell; the caller chooses it).
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The folder itself.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The staged files before packing (stage `payload`).
    #[must_use]
    pub fn payload(&self) -> PathBuf {
        self.root.join("payload")
    }

    /// The folder with the ONE package file (stages `package`, `sign`).
    #[must_use]
    pub fn out(&self) -> PathBuf {
        self.root.join("out")
    }

    /// Signature files, SBOM, checksums, attestation (stages `sign`, `provenance`).
    #[must_use]
    pub fn proofs(&self) -> PathBuf {
        self.root.join("proofs")
    }

    /// The receipt of the cell (stage `receipt`): the [`Artifact`](fs_kernel_catalogs::software::Artifact) as a file, which
    /// the command `record` puts into the catalog.
    #[must_use]
    pub fn receipt(&self) -> PathBuf {
        self.root.join("receipt")
    }
}
