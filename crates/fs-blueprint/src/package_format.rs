//! Pattern: Strategy (one trait, `PackageFormat`: the container a finished `RpmSpec` is written into; a new container is a new object and no existing file changes).
//!
//! The spec is the one description of a package (files, relations); a format only decides the file. The MSI is a third container, but it needs a stage folder and a
//! `main.wxs` (a different shape of result), so it keeps its own path in `package_msi`.

use crate::rpm_spec::RpmSpec;
use std::path::{Path, PathBuf};

/// Pattern: Strategy – writes the package described by an `RpmSpec` as one file of a container format.
pub trait PackageFormat {
    /// The word of the format as the command line and the messages say it (`rpm`, `deb`).
    fn word(&self) -> &'static str;
    /// Writes the package into `dir` (made when missing) and returns the path of the file. Never signs: signing is the CI.
    ///
    /// # Errors
    /// A text when a value is not allowed in the format or the file cannot be written.
    fn write_into(&self, spec: &RpmSpec, dir: &Path) -> Result<PathBuf, String>;
}

/// The RPM container (the adapter over the `rpm` crate is `RpmSpec::write_into`).
pub struct RpmFormat;

impl PackageFormat for RpmFormat {
    fn word(&self) -> &'static str {
        "rpm"
    }
    fn write_into(&self, spec: &RpmSpec, dir: &Path) -> Result<PathBuf, String> {
        spec.write_into(dir)
    }
}
