//! Pattern: Template method – the fixed stages of one cell; each stage is a `Task<BuildCtx>` (the same trait the
//! lift and flow steps use), so the build is "a workflow like every other" and `run_all` runs it.

use std::path::Path;

use fs_kernel_catalogs::software::{Cell, Declaration};
use fs_release_chain::sys::Runner;

use crate::bench::Bench;
use crate::workshop::Workshop;

/// The stages of one cell, in order. The workflow only NAMES them; what happens inside is the business of the
/// objects: `payload` and `check` ask the work object, `package` and `smoke` the packager, `sign` the signer,
/// `provenance` the proof objects, `publish` every destination that accepts the target, `receipt` writes the
/// artifact (hash AFTER signing, mirrors) for the command `record`.
///
/// The order is fixed for a reason: `smoke` and `provenance` see the SIGNED file, and nothing is published that was
/// not smoke-tested. A stage range (`--from sign`) lets the stages that need secrets run in their own CI job.
pub const STAGES: [&str; 8] = [
    "payload",
    "check",
    "package",
    "sign",
    "smoke",
    "provenance",
    "publish",
    "receipt",
];

/// What every stage sees. A stage is a `fs_release_chain::task::Task<BuildCtx>`; it reads the result of the stage
/// before from the [`Bench`] and is idempotent (finds its own result and reports it as done).
pub struct BuildCtx<'a> {
    /// The cell that is built.
    pub cell: &'a Cell,
    /// Its declaration.
    pub declaration: &'a Declaration,
    /// The objects.
    pub shop: &'a Workshop,
    /// The checkout of the package's repository at the release tag.
    pub checkout: &'a Path,
    /// The cell's working folder.
    pub bench: &'a Bench,
    /// Starts programs (a test steers all of it).
    pub sys: &'a dyn Runner,
}
