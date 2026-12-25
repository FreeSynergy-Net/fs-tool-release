//! `fs-floor-check <repo root> --floor <data file> [--pinned <pinned data file>]`: rc 0 green, 1 findings, 2 not run (RED for the caller).
//!
//! Pattern: none (the command line around [`fs_tool_floor_check::check`]).

use std::path::PathBuf;
use std::process::ExitCode;

use fs_tool_floor_check::check;

const USAGE: &str = "usage: fs-floor-check <repo root> --floor <data file> [--pinned <pinned data file>]\n\
exit 0 = no finding, 1 = findings, 2 = not run (bad data file, unreadable input, unknown option, an option without value or given twice); exit 2 is RED for callers.\n\
Limit: the walk over manifests does not follow symlinks (a symlinked folder or manifest is not read).";

/// The value of an option: it must be there and the option must not be given twice (a missing value would otherwise turn `--pinned` off).
fn take(slot: &mut Option<PathBuf>, name: &str, value: Option<String>) -> Result<(), String> {
    match (slot.is_some(), value) {
        (true, _) => Err(format!("{name} is given twice")),
        (false, None) => Err(format!("{name} needs a value")),
        (false, Some(v)) => {
            *slot = Some(PathBuf::from(v));
            Ok(())
        }
    }
}

/// The command line: repo root, floor file, pinned file (each may be absent).
type Args = (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>);

fn parse() -> Result<Args, String> {
    let mut args = std::env::args().skip(1);
    let (mut root, mut floor, mut pinned) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--floor" => take(&mut floor, "--floor", args.next())?,
            "--pinned" => take(&mut pinned, "--pinned", args.next())?,
            _ if root.is_none() && !arg.starts_with('-') => root = Some(PathBuf::from(arg)),
            _ => return Err(format!("unknown option or second root {arg}")),
        }
    }
    Ok((root, floor, pinned))
}

fn main() -> ExitCode {
    let (root, floor, pinned) = match parse() {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("floor gate NOT RUN: {error}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let (Some(root), Some(floor)) = (root, floor) else {
        eprintln!("floor gate NOT RUN: a repo root and --floor are needed\n{USAGE}");
        return ExitCode::from(2);
    };
    match check(&root, &floor, pinned.as_deref()) {
        Ok(report) if report.findings.is_empty() => {
            println!("floor: 0 findings");
            ExitCode::SUCCESS
        }
        Ok(report) => {
            for line in &report.findings {
                println!("{line}");
            }
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("floor gate NOT RUN: {error}");
            ExitCode::from(2)
        }
    }
}
