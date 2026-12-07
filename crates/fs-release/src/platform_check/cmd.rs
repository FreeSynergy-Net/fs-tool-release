//! Pattern: Facade (the command line of `platform-check` in, [`check`] behind it; rc 0 ran, rc 1 something could NOT RUN, rc 2 the report cannot be written).

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use clap::Args;
use fs_release_chain::sys::{SystemClock, SystemRunner};

use super::{check, exit_code, table, Request, Row};

/// `cargo check` per crate for one mobile target, one table; information only (rc 1 = something could NOT RUN).
#[derive(Args, Clone)]
pub struct PlatformArgs {
    /// The checkout to check.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The Rust target, e.g. aarch64-linux-android.
    #[arg(long)]
    target: String,
    /// Space separated crate names; empty = every member of the workspace.
    #[arg(long, default_value = "", allow_hyphen_values = true)]
    packages: String,
    /// No further crate is started after this many minutes.
    #[arg(long, default_value_t = 60)]
    time_limit_minutes: u64,
    /// Also write the table to this file (rewritten after every crate).
    #[arg(long)]
    report: Option<PathBuf>,
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &PlatformArgs) -> i32 {
    let req = Request {
        root: a.dir.clone(),
        target: a.target.clone(),
        packages: a.packages.split_whitespace().map(String::from).collect(),
        ndk: std::env::var_os("ANDROID_NDK_LATEST_HOME").map(PathBuf::from),
        time_limit: Duration::from_secs(a.time_limit_minutes.saturating_mul(60)),
    };
    let write = |rows: &[Row]| {
        let Some(path) = &a.report else { return true };
        fs::File::create(path)
            .and_then(|mut f| f.write_all(table(&req.target, rows).as_bytes()))
            .map_err(|e| eprintln!("fs-release platform-check: {}: {e}", path.display()))
            .is_ok()
    };
    let rows = check(
        &req,
        &SystemRunner::default(),
        &SystemClock::new(),
        &mut |r| {
            write(r);
        },
    );
    print!("{}", table(&req.target, &rows));
    if write(&rows) {
        exit_code(&rows)
    } else {
        2
    }
}
