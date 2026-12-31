//! Pattern: Facade (command line of the small binary the CI installs: `fs-tool-program-data mode|check|legal-paths [DIR]`).

use std::path::PathBuf;
use std::process::ExitCode;

use fs_tool_program_data::cli;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let root = args
        .next()
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    ExitCode::from(u8::try_from(cli::run(&command, &root)).unwrap_or(2))
}
