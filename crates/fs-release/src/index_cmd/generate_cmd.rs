//! Pattern: Facade (the command dispatch and `generate`: refuse early, run once, write all or nothing).

use fs_tool_index_generator::{parse_dropped_file, read_index_dir, rows_of_index};
use fs_tool_index_github::{
    fetch_locks, generate_to_folder, read_locks_dir, verify_manifest, write_locks, write_manifest,
    Gh, OriginReader, Pruning, RunError,
};

use std::path::Path;

use super::args::{FetchLocksArgs, GenerateArgs, IndexArgs, IndexSub};
use super::compare_cmd::compare_dirs;

const GH_PATHS: [&str; 2] = ["/usr/bin/gh", "/usr/local/bin/gh"];
const GIT_PATHS: [&str; 2] = ["/usr/bin/git", "/usr/local/bin/git"];

/// Exit code of "GitHub could not be asked" (the rate limit, the API unreachable): the night does not count, it is neither equal nor different.
pub const COULD_NOT_ASK: i32 = 3;

/// The commit a checkout is at, or `unknown`.
fn commit_of(dir: &Path) -> String {
    GIT_PATHS
        .iter()
        .find(|p| Path::new(p).is_file())
        .and_then(|git| {
            std::process::Command::new(git)
                .arg("-C")
                .arg(dir)
                .args(["rev-parse", "HEAD"])
                .output()
                .ok()
        })
        .filter(|o| o.status.success())
        .map_or_else(
            || "unknown".to_string(),
            |o| String::from_utf8_lossy(&o.stdout).trim().to_string(),
        )
}

/// The exit code of a failed run: 3 when GitHub could not be asked, 1 for everything else that is red.
#[must_use]
pub fn exit_code(why: &RunError) -> i32 {
    match why {
        RunError::CouldNotAsk(_) => COULD_NOT_ASK,
        RunError::Red(_) => 1,
    }
}

/// Runs one index command. The LAST line of stdout is always one `key=value` summary line starting with `result=`; the exit code is 0 for
/// success, 1 for a red run or a difference, 3 when GitHub could not be asked.
#[must_use]
pub fn run(args: &IndexArgs) -> i32 {
    match &args.command {
        IndexSub::Compare(c) => {
            match compare_dirs(
                &c.generated,
                &c.reference,
                c.additions.as_deref(),
                c.dropped.as_deref(),
            ) {
                Ok(done) => {
                    println!("{}", done.text);
                    println!("{}", done.line(&commit_of(&c.reference)));
                    i32::from(!done.equal)
                }
                Err(why) => {
                    eprintln!("{why}");
                    println!("result=red reason=unreadable-folder");
                    1
                }
            }
        }
        IndexSub::Generate(g) => generate(g),
        IndexSub::FetchLocks(f) => fetch_locks_cmd(f),
        IndexSub::Manifest(v) => match write_manifest(&v.site) {
            Ok(files) => {
                println!("MANIFEST.sha256 written over {files} files");
                println!("result=manifest-written files={files}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                println!("result=red reason=manifest");
                1
            }
        },
        IndexSub::Verify(v) => match verify_manifest(&v.site) {
            Ok(files) => {
                println!("the site matches its MANIFEST.sha256: {files} files");
                println!("result=verified files={files}");
                0
            }
            Err(why) => {
                eprintln!("{why}");
                println!("result=red reason=manifest");
                1
            }
        },
    }
}

/// `fetch-locks`: every tracked `Cargo.lock` (root and nested) of every live repo into an empty folder. rc 0 written, 3 GitHub could not be asked, 1 red; the LAST line is `result=...`.
fn fetch_locks_cmd(args: &FetchLocksArgs) -> i32 {
    let fetched = Gh::production(&GH_PATHS)
        .map_err(|_| RunError::Red("no gh at a listed path".to_string()))
        .and_then(|gh| {
            fetch_locks(&gh).map_err(|why| match why {
                fs_tool_index_github::CollectError::CouldNotAsk(m) => RunError::CouldNotAsk(m),
                fs_tool_index_github::CollectError::Red(m) => RunError::Red(m),
            })
        });
    let fetched = match fetched {
        Ok(fetched) => fetched,
        Err(why) => {
            eprintln!("{why}");
            println!("result={}", why.word());
            return exit_code(&why);
        }
    };
    if let Err(why) = write_locks(&args.out, &fetched) {
        eprintln!("{why}");
        println!("result=red reason=write");
        return 1;
    }
    for name in &fetched.no_lock {
        println!("no lock: {name}");
    }
    println!(
        "result=fetched fetched={} no_lock={}",
        fetched.files.len(),
        fetched.no_lock.len()
    );
    0
}

fn generate(args: &GenerateArgs) -> i32 {
    let old_commit = commit_of(&args.old_index);
    let pruning = match pruning_of(args) {
        Ok(pruning) => pruning,
        Err(why) => {
            eprintln!("{why}");
            println!("result=red reason=locks old_index_commit={old_commit}");
            return 1;
        }
    };
    let outcome = Gh::production(&GH_PATHS)
        .map_err(|_| RunError::Red("no gh at a listed path".to_string()))
        .and_then(|gh| {
            let origin = OriginReader::production(&GIT_PATHS, &args.tool_checkout)?;
            generate_to_folder(
                &origin,
                &gh,
                &args.scratch,
                &args.old_index,
                &args.out,
                pruning.as_ref(),
            )
        });
    match outcome {
        Ok(written) => {
            for (path, text, reason) in [
                (
                    &args.import_triples,
                    &written.import_triples,
                    "import-triples",
                ),
                (&args.dropped_out, &written.dropped_list, "dropped-out"),
            ] {
                if let Some(path) = path {
                    if let Err(why) = write_new(path, text) {
                        eprintln!("{why}");
                        println!("result=red reason={reason} old_index_commit={old_commit}");
                        return 1;
                    }
                }
            }
            println!(
                "{} index files written to {}, {} releases or assets refused",
                written.files,
                args.out.display(),
                written.refused
            );
            if args.locks.is_some() {
                println!("{} versions left out by the locks rule", written.dropped);
            }
            for line in &written.unserved {
                println!("  {line}");
            }
            for reason in &written.reasons {
                println!("  refused: {reason}");
            }
            println!(
                "result=written files={} refused={} dropped={} tool_sha={} import_commit={} old_index_commit={old_commit}",
                written.files,
                written.refused,
                written.dropped,
                written.tool_commit,
                written.import_commit
            );
            0
        }
        Err(why) => {
            eprintln!("{why}");
            println!("result={} old_index_commit={old_commit}", why.word());
            exit_code(&why)
        }
    }
}

/// Writes `text` to a file that must not exist yet (a file that is there is never overwritten).
fn write_new(path: &Path, text: &str) -> Result<(), String> {
    use std::io::Write as _;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The pruning of a run: the locks folder, the last deployed index and the dropped file of the earlier runs (the last two only with the first).
fn pruning_of(args: &GenerateArgs) -> Result<Option<Pruning>, String> {
    let Some(locks) = &args.locks else {
        return Ok(None);
    };
    let mut pruning = Pruning::new(read_locks_dir(locks)?);
    if let Some(served) = &args.served {
        pruning.served = rows_of_index(&read_index_dir(served)?)?;
    }
    if let Some(file) = &args.dropped_in {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        pruning.remembered =
            parse_dropped_file(&text).map_err(|why| format!("{}: {why}", file.display()))?;
    }
    Ok(Some(pruning))
}
