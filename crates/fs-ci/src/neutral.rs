//! Pattern: Facade (the command line of `check-neutral` in, the scan of `fs-neutral-check` behind it; rc 0 clean or `--mode warn`/`off`, rc 1 a finding, rc 2 bad input).
//!
//! `fs-release check-neutral [dir] [--mode off|warn|block]`: no toolkit (name, type, unit) in the contracts and data of a checkout. The same library
//! call runs in CI (step of the shared `check.yml`) and, later, when forms.db imports a description.

use std::path::PathBuf;

use clap::Args;
use fs_neutral_check::Mode;

/// No toolkit (name, type, unit) in the contracts and data of a checkout: schema, forms, blocks (rc 1 = a finding, `--mode warn` keeps rc 0).
#[derive(Args, Clone)]
pub struct NeutralArgs {
    /// The checkout to scan.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// `off` (nothing), `warn` (print, rc 0) or `block` (a finding is rc 1).
    #[arg(long, default_value = "block")]
    mode: String,
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &NeutralArgs) -> i32 {
    let Some(mode) = Mode::parse(&a.mode) else {
        eprintln!(
            "fs-release check-neutral: --mode {}: use off, warn or block",
            a.mode
        );
        return 2;
    };
    fs_neutral_check::cli::run(&a.dir, mode)
}
