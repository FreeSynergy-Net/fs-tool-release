//! `fs-ci test-cfg run | clean`.

use std::path::PathBuf;
use std::process::Command;

use clap::{Args, Subcommand};

use super::data::{parse, Entry, DATA};
use super::plan::{flags, plan, Plan};
use super::scan::findings;

/// Arguments of `fs-ci test-cfg`.
#[derive(Args, Debug)]
pub struct TestCfgArgs {
    #[command(subcommand)]
    sub: Sub,
}

#[derive(Subcommand, Debug)]
enum Sub {
    /// Runs the command once per cfg the list names for this repo (`--cfg` appended to RUSTFLAGS, own target dir, FS_TEST_CFG set).
    Run(RunArgs),
    /// The check leg of every repo: a listed cfg that the repo sets itself is red.
    Clean(CleanArgs),
}

#[derive(Args, Debug)]
struct RunArgs {
    /// The repo (`OWNER/NAME`); default: `GITHUB_REPOSITORY`.
    #[arg(long)]
    repo: Option<String>,
    /// The ref; default: `GITHUB_REF`.
    #[arg(long)]
    git_ref: Option<String>,
    /// The checkout the command runs in.
    #[arg(long, default_value = ".")]
    dir: PathBuf,
    /// Another list (tests; default: the list of the tool).
    #[arg(long)]
    data: Option<PathBuf>,
    /// The folder for the own target dirs; default: `RUNNER_TEMP`, else `FS_TEST_CFG_DIR` (never `/tmp`).
    #[arg(long)]
    target_base: Option<PathBuf>,
    /// The command (after `--`).
    #[arg(last = true, required = true)]
    command: Vec<String>,
}

#[derive(Args, Debug)]
struct CleanArgs {
    /// The checkout.
    #[arg(long, default_value = ".")]
    dir: PathBuf,
    /// Another list (tests; default: the list of the tool).
    #[arg(long)]
    data: Option<PathBuf>,
}

fn load(data: Option<&PathBuf>) -> Result<Vec<Entry>, String> {
    let text = match data {
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?,
        None => DATA.to_string(),
    };
    parse(&text)
}

fn run_cmd(a: &RunArgs) -> i32 {
    let entries = match load(a.data.as_ref()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("test-cfg: bad data: {e}");
            return 2;
        }
    };
    let repo = a
        .repo
        .clone()
        .or_else(|| std::env::var("GITHUB_REPOSITORY").ok())
        .unwrap_or_default();
    let git_ref = a
        .git_ref
        .clone()
        .or_else(|| std::env::var("GITHUB_REF").ok())
        .unwrap_or_default();
    let cfgs = match plan(&entries, &repo, &git_ref) {
        Plan::Skip(why) => {
            println!("gates-skipped: test-cfg ({why})");
            return 0;
        }
        Plan::Run(c) => c,
    };
    if std::env::var_os("CARGO_ENCODED_RUSTFLAGS").is_some() {
        eprintln!("test-cfg REFUSED: CARGO_ENCODED_RUSTFLAGS is set (the cfg is appended to RUSTFLAGS only)");
        return 2;
    }
    let base = a
        .target_base
        .clone()
        .or_else(|| std::env::var_os("RUNNER_TEMP").map(PathBuf::from))
        .or_else(|| std::env::var_os("FS_TEST_CFG_DIR").map(PathBuf::from));
    let Some(base) = base else {
        eprintln!("test-cfg NOT RUN: set RUNNER_TEMP or FS_TEST_CFG_DIR (a folder below /srv/FreeSynergy/.scratch, never /tmp) for the own target dir");
        return 64;
    };
    let Some((program, rest)) = a.command.split_first() else {
        return 2;
    };
    let mut rc = 0;
    for cfg in cfgs {
        let target = base.join(format!("target-cfg-{cfg}"));
        println!(
            "test-cfg: leg with --cfg {cfg} (own target dir {})",
            target.display()
        );
        let status = Command::new(program)
            .args(rest)
            .current_dir(&a.dir)
            .env(
                "RUSTFLAGS",
                flags(std::env::var("RUSTFLAGS").ok().as_deref(), &cfg),
            )
            .env("CARGO_TARGET_DIR", &target)
            .env("FS_TEST_CFG", &cfg)
            .status();
        match status {
            Ok(s) if s.success() => {}
            Ok(s) => rc = rc.max(s.code().unwrap_or(1)),
            Err(e) => {
                eprintln!("test-cfg: cannot run {program}: {e}");
                rc = rc.max(2);
            }
        }
    }
    rc
}

fn clean_cmd(a: &CleanArgs) -> i32 {
    let entries = match load(a.data.as_ref()) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("test-cfg: bad data: {e}");
            return 2;
        }
    };
    let names: Vec<String> = entries.into_iter().map(|e| e.name).collect();
    let found = findings(&a.dir, &names);
    for f in &found {
        println!("test-cfg clean: {f}");
    }
    println!(
        "test-cfg clean: {} finding(s) for {} listed cfg(s)",
        found.len(),
        names.len()
    );
    i32::from(!found.is_empty())
}

/// Runs the subcommand; the exit code.
#[must_use]
pub fn run(args: &TestCfgArgs) -> i32 {
    match &args.sub {
        Sub::Run(a) => run_cmd(a),
        Sub::Clean(a) => clean_cmd(a),
    }
}
