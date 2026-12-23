//! Pattern: Facade (the command dispatch and `generate`: refuse early, run once, write all or nothing).

use std::path::Path;

use fs_tool_index_github::{generate_index, Gh, OriginReader};

use super::args::{GenerateArgs, IndexArgs, IndexSub};
use super::compare_cmd::compare_dirs;

const GH_PATHS: [&str; 2] = ["/usr/bin/gh", "/usr/local/bin/gh"];
const GIT_PATHS: [&str; 2] = ["/usr/bin/git", "/usr/local/bin/git"];

/// Runs one index command; the exit code is 0 for success, 1 for a refusal or a red run.
#[must_use]
pub fn run(args: &IndexArgs) -> i32 {
    let result = match &args.command {
        IndexSub::Compare(c) => compare_dirs(&c.generated, &c.reference),
        IndexSub::Generate(g) => generate(g),
    };
    match result {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(text) => {
            eprintln!("{text}");
            1
        }
    }
}

fn empty_or_missing(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        return Ok(());
    }
    let mut entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if entries.next().is_some() {
        return Err(format!("the output folder {} is not empty", dir.display()));
    }
    Ok(())
}

fn generate(args: &GenerateArgs) -> Result<String, String> {
    empty_or_missing(&args.out)?;
    let gh = Gh::production(&GH_PATHS).map_err(|_| "no gh at a listed path".to_string())?;
    let origin = OriginReader::production(&GIT_PATHS, &args.tool_checkout)?;
    let run = generate_index(
        &origin,
        &gh,
        &args.scratch,
        &args.old_index,
        &std::collections::BTreeMap::new(),
    )?;
    if !run.report.red.is_empty() {
        return Err(format!("RED, nothing written: {:?}", run.report.red));
    }
    for (path, text) in &run.report.files {
        let file = args.out.join(path);
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok(format!(
        "{} index files written to {}, {} releases or assets refused",
        run.report.files.len(),
        args.out.display(),
        run.refusals.len()
    ))
}
