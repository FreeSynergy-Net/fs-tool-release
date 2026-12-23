//! Pattern: Facade (the command dispatch and `generate`: refuse early, run once, write all or nothing).

use fs_tool_index_github::{generate_to_folder, Gh, OriginReader};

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

fn generate(args: &GenerateArgs) -> Result<String, String> {
    let gh = Gh::production(&GH_PATHS).map_err(|_| "no gh at a listed path".to_string())?;
    let origin = OriginReader::production(&GIT_PATHS, &args.tool_checkout)?;
    let written = generate_to_folder(&origin, &gh, &args.scratch, &args.old_index, &args.out)?;
    let mut text = format!(
        "{} index files written to {}, {} releases or assets refused",
        written.files,
        args.out.display(),
        written.refused
    );
    for reason in &written.reasons {
        text.push_str("\n  refused: ");
        text.push_str(reason);
    }
    Ok(text)
}
