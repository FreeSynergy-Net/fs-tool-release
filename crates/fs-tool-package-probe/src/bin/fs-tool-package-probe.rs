//! Pattern: Facade (command line of the stand-in: see `fs_tool_package_probe::cli`).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(u8::try_from(fs_tool_package_probe::cli::run(&args)).unwrap_or(2))
}
