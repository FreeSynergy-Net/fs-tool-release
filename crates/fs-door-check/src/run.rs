//! One run of the gate.
//!
//! Pattern: Facade - one call joins list, switches, clippy and judge.

use std::path::PathBuf;

use crate::{clippy, features, judge, switches, CentralList, Exceptions, Report};

/// Pattern: Value Object - what one run checks.
pub struct Options {
    /// The workspace root of the repo under test.
    pub root: PathBuf,
    /// The folder with the central `clippy.toml`, `allow.toml` and `features.toml`.
    pub conf: PathBuf,
    /// Name of the repo (key of the exception list).
    pub repo: String,
    /// Only these packages (empty = the whole workspace).
    pub packages: Vec<String>,
    /// Add `--locked`.
    pub locked: bool,
}

/// Runs the gate once.
///
/// # Errors
/// The gate could not run (list unreadable, a switch that turns clippy off, cargo failed): never green.
pub fn check(options: &Options) -> Result<Report, String> {
    let list = CentralList::read(&options.conf.join("clippy.toml"))?;
    let exceptions = Exceptions::read(&options.conf.join("allow.toml"))?;
    switches::refuse(&options.root)?;
    let manifests = features(options)?;
    let uses = match clippy::run(options, &list)? {
        None => Report::nothing_to_check(&list),
        Some(evidence) => judge(&evidence, &exceptions, &options.repo),
    };
    Ok(uses.after(manifests))
}
