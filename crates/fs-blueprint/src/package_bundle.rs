//! Pattern: Template method (the road of a standalone program: the hooks of `ProgramRoad` for the shared program package, no second packaging path).
//!
//! `fs-<name>-bundle`: the files of the program package plus `/usr/bin/fs-<name>`. Host and modules are linked in, so it requires only
//! `freesynergy-filesystem`; it owns the same description files as `fs-<name>`, so the two conflict. No `Recommends` of a frontend package: that one
//! requires `fs-<name>`.
//! No `Recommends` of a recommended module either: it is linked into the binary like every other.

use crate::cli::Options;
use crate::model::Blueprint;
use crate::package_module::{check_arch, read, FILESYSTEM};
use crate::package_road::ProgramRoad;
use crate::package_rpm::program_package;
use crate::rpm_spec::{Req, RpmSpec, SpecFile};
use std::io::Write;
use std::path::Path;

/// What `bundle_spec` needs besides the blueprint folder.
pub struct BundleInput<'a> {
    /// The built binary of `fs-bundle-<name>`.
    pub binary: &'a Path,
    /// `x86_64` or `aarch64`.
    pub arch: &'a str,
    pub release: &'a str,
}

struct BundleRoad<'a> {
    arch: &'a str,
    binary: Vec<u8>,
}

impl ProgramRoad for BundleRoad<'_> {
    fn package(&self, program: &str) -> String {
        format!("fs-{program}-bundle")
    }

    fn arch(&self) -> &str {
        self.arch
    }

    fn exec(&self, program: &str) -> String {
        format!("fs-{program}")
    }

    fn requires(&self, _: &Blueprint) -> Result<Vec<Req>, String> {
        Ok(vec![Req {
            name: FILESYSTEM.into(),
            ..Req::default()
        }])
    }

    fn files(&self, program: &str) -> Vec<SpecFile> {
        vec![SpecFile {
            dest: format!("/usr/bin/fs-{program}"),
            bytes: Some(self.binary.clone()),
            mode: 0o755,
            config: false,
        }]
    }

    fn conflicts(&self, program: &str) -> Vec<String> {
        vec![format!("fs-{program}")]
    }
}

/// The package `fs-<name>-bundle` of a blueprint folder and the built binary.
///
/// # Errors
/// A text when the CPU is not supported, the binary cannot be read, or the program package would be refused.
pub fn bundle_spec(bp: &Blueprint, folder: &Path, i: &BundleInput) -> Result<RpmSpec, String> {
    check_arch(i.arch)?;
    let road = BundleRoad {
        arch: i.arch,
        binary: read(i.binary)?,
    };
    program_package(bp, folder, &road, i.release)
}

/// The words `(--binary, --arch, --rpm-release)` of the command and the checked blueprint as a package; `Err(code)`: the findings are already printed.
pub(crate) fn from_words(
    (binary, arch, release): (Option<&Path>, Option<&str>, &str),
    o: &Options,
    out: &mut dyn Write,
) -> Result<Result<RpmSpec, i32>, String> {
    let binary = binary.ok_or("package bundle needs --binary FILE (the built program)")?;
    let (bp, folder) = match crate::cli_frontend::load(o, "bundle", out)? {
        Ok(loaded) => loaded,
        Err(code) => return Ok(Err(code)),
    };
    let input = BundleInput {
        binary,
        arch: arch.unwrap_or(std::env::consts::ARCH),
        release,
    };
    bundle_spec(&bp, &folder, &input).map(Ok)
}
