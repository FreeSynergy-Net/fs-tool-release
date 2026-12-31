//! Pattern: Facade (the command line of `fs-ci run-gates` in, one gate run or one shadow run out).

use std::path::PathBuf;
use std::time::Duration;

use clap::{Args, ValueEnum};

use super::session::{self, Request};
use super::shadow;
use super::subject::Flags;

/// The run profile. `check` is the plan of scripts/gates.sh; `windows` runs the same plan on a Windows runner, where a bridged step without bash
/// is red (R3). Any other name is refused by the command line (rc 2).
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Check,
    Windows,
}

/// `fs-ci run-gates [--like-ci|--audit|--no-test] [--library] [--profile check|windows] [--tool-dir DIR] [--shadow] <root>`
#[allow(clippy::struct_excessive_bools)] // command line flags, one per switch of gates.sh
#[derive(Args, Debug, Clone)]
pub struct RunGatesArgs {
    /// The checkout to check (the repo root).
    root: PathBuf,
    /// The checkout of the tool (fs-tool-release) whose `scripts/` the bridges run and whose `RUST_VERSION` pins the toolchain.
    #[arg(long, default_value = ".")]
    tool_dir: PathBuf,
    /// The run profile.
    #[arg(long, value_enum, default_value = "check")]
    profile: Profile,
    /// Also the lint job of CI (shellcheck, actionlint, self tests), clippy for Windows and the msrv check.
    #[arg(long)]
    like_ci: bool,
    /// The full audit: like-ci plus every test profile of the caller as its own step (`scripts/gates.sh` calls it by its own old flag name).
    #[arg(long = "audit", conflicts_with = "no_test")]
    full_audit: bool,
    /// Like-ci without the test steps (test, doctest, landing runs, self tests).
    #[arg(long)]
    no_test: bool,
    /// Demand library mode (also `FS_GATES_LIBRARY=1`): red when the repo is not a library without a committed Cargo.lock.
    #[arg(long)]
    library: bool,
    /// The time one step may take before it is stopped and red.
    #[arg(long, default_value_t = 240)]
    step_timeout_minutes: u64,
    /// Run the old scripts/gates.sh and this binary on the same checkout and print every difference; the old rc decides.
    #[arg(long)]
    shadow: bool,
}

/// Exit code: 0 green, 1 a step is red, 2 bad input (the run is refused).
#[must_use]
pub fn run(args: &RunGatesArgs) -> i32 {
    let library_from_environment = std::env::var("FS_GATES_LIBRARY").is_ok_and(|v| !v.is_empty());
    let flags = Flags {
        like_ci: args.like_ci || args.full_audit || args.no_test,
        full_audit: args.full_audit,
        no_test: args.no_test,
        library_demanded: args.library || library_from_environment,
    };
    if args.step_timeout_minutes == 0 {
        eprintln!("gates FAILED: --step-timeout-minutes must be at least 1");
        return 2;
    }
    let request = Request {
        root: args.root.clone(),
        tool: args.tool_dir.clone(),
        flags,
        timeout: Duration::from_secs(args.step_timeout_minutes.saturating_mul(60)),
    };
    let _ = args.profile;
    if args.shadow {
        shadow::run(&request)
    } else {
        session::run(&request)
    }
}
