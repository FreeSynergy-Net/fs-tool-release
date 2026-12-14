//! Shared helpers of the integration tests.

use std::path::{Path, PathBuf};

use fs_okf::cli::{Args, Mode};

#[must_use]
pub fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[must_use]
pub fn args(bundle: &str, data: &Path, mode: Mode) -> Args {
    Args {
        knowledge: fixture(bundle),
        data: data.to_path_buf(),
        mode,
    }
}
