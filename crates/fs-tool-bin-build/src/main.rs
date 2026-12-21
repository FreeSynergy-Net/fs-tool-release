//! `fs-tool-bin-build <repo root> --conf <file> [--locked] [--os <os>]`: rc 0 green (or no row for this OS), 1 a binary crate does not build, 2 could not run.
//!
//! Pattern: none (the command line around [`fs_tool_bin_build::plan`]).

use std::path::PathBuf;
use std::process::{Command, ExitCode};

use fs_tool_bin_build::{plan, rows};

fn run() -> Result<bool, String> {
    let (mut root, mut conf, mut locked) = (None, None, false);
    let mut os = std::env::consts::OS.to_owned();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--conf" => conf = args.next().map(PathBuf::from),
            "--os" => os = args.next().ok_or("--os needs a value")?,
            "--locked" => locked = true,
            _ => root = Some(PathBuf::from(a)),
        }
    }
    let root = root.ok_or("usage: fs-tool-bin-build <repo root> --conf <file> [--locked]")?;
    let conf = conf.ok_or("--conf <platforms.toml> is required")?;
    let text = std::fs::read_to_string(&conf).map_err(|e| format!("{}: {e}", conf.display()))?;
    let all = rows(&text)?;
    let Some(row) = all.iter().find(|p| p.os == os) else {
        println!(
            "bin-build: no row for os {os} in {}: nothing built",
            conf.display()
        );
        return Ok(true);
    };
    let meta = cargo_metadata::MetadataCommand::new()
        .current_dir(&root)
        .no_deps()
        .exec()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    let plan = plan(&meta, row, locked);
    println!(
        "bin-build {} ({}): {} binary crate(s)",
        row.name,
        row.runner,
        plan.builds.len()
    );
    for (name, reason) in &plan.skipped {
        println!("  skipped {name}: {reason}");
    }
    let mut red = Vec::new();
    for b in &plan.builds {
        let ok = Command::new("cargo")
            .args(&b.args)
            .current_dir(&root)
            .status()
            .map_err(|e| format!("cargo could not start: {e}"))?
            .success();
        println!("  {} {}", if ok { "green" } else { "RED  " }, b.package);
        if !ok {
            red.push(b.package.as_str());
        }
    }
    if red.is_empty() {
        println!("GREEN bin-build");
    } else {
        eprintln!(
            "bin-build RED: {} (default features only; a dev or test feature must not be needed)",
            red.join(", ")
        );
    }
    Ok(red.is_empty())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("bin-build NOT RUN: {e}");
            ExitCode::from(2)
        }
    }
}
