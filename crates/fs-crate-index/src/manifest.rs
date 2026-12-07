//! Pattern: Adapter (`cargo metadata --no-deps` of a source checkout, for the semver gate and the dependency order of `scan`; nothing is built, nothing is resolved).

use std::path::Path;
use std::process::Command;

use anyhow::{ensure, Context, Result};

/// The metadata of the workspace in `source`.
pub(crate) fn metadata(source: &Path) -> Result<serde_json::Value> {
    let out = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(source)
        .output()
        .context("cannot start cargo metadata")?;
    ensure!(
        out.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(serde_json::from_slice(&out.stdout)?)
}
