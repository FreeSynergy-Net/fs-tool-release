//! Pattern: Facade (command line in, one line and an exit code out).

use clap::{Parser, Subcommand};

use crate::apply::{apply, not_entered, ApplyArgs};
use crate::library_plan::{plan as library_plan, LibraryPlanArgs};
use crate::lock::{lock, LockArgs};
use crate::publish::{publish, PublishArgs};
use crate::scan::{scan, ScanArgs};
use crate::semver::{gate, SemverArgs};
use crate::wait::{wait, WaitArgs};
use crate::yank::{check_lines, yank, CheckLinesArgs, YankArgs};

#[derive(Parser)]
#[command(
    name = "fs-crate-index",
    version,
    about = "Write crate versions into the git index registry (pull path: scan = job 1, apply = job 2)"
)]
struct Cli {
    #[command(subcommand)]
    command: Sub,
}

#[derive(Subcommand)]
enum Sub {
    /// Job 1 (read only): new tags of the allowed repos -> checks, `cargo package`, semver gate -> plan and `.crate` files.
    Scan(ScanArgs),
    /// Job 2: enter the planned crates into the registry checkout, one commit each (no push).
    Apply(ApplyArgs),
    /// Enter ONE packaged `.crate` (used by `apply`; also the unit of the tests).
    Publish(PublishArgs),
    /// The semver gate alone (the one implementation: baseline = newest registry version; first version = green, registry not reachable = RED).
    Semver(SemverArgs),
    /// Library release: the publishable crates of the workspace and which are security-listed (JSON); refuses a repo without a tracked Cargo.lock.
    LibraryPlan(LibraryPlanArgs),
    /// Make the `Cargo.lock` of a library repo from the registry (own commit with `--commit`), or with `--check` check the committed one against the index (complete, checksums, not yanked).
    Lock(LockArgs),
    /// Wait for a version to show up in the index; after the time a clear blocker text.
    Wait(WaitArgs),
    /// Withdraw ONE version (`yanked: true` in its line; line and `.crate` stay; reason in the commit message; one commit, no push; already yanked = RED, nothing changed).
    Yank(YankArgs),
    /// Gate on the index: no live line may depend on an own crate through another registry (e.g. crates.io).
    CheckIndexLines(CheckLinesArgs),
}

/// `apply`, then the check that every `--expect` version was entered; the entered versions also go to the job summary.
fn apply_expected(a: &ApplyArgs) -> anyhow::Result<Vec<String>> {
    let entered = apply(a)?;
    if let Some(file) = &a.summary {
        use std::io::Write as _;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(file)?;
        writeln!(f, "### crate-index apply: {} entered", entered.len())?;
        for line in &entered {
            writeln!(f, "- {line}")?;
        }
    }
    let missing = not_entered(&entered, &a.expect);
    anyhow::ensure!(
        missing.is_empty(),
        "expected but NOT entered: {} ({} entered)",
        missing.join(", "),
        entered.len()
    );
    Ok(entered)
}

fn report<T>(what: &str, r: anyhow::Result<T>, ok: impl FnOnce(T) -> String) -> i32 {
    match r {
        Ok(v) => {
            println!("GREEN {what} {}", ok(v));
            0
        }
        Err(e) => {
            println!("RED {what}: {e:#}");
            1
        }
    }
}

/// Parses the command line, runs it and returns the exit code.
#[must_use]
pub fn main_with(args: Vec<String>) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    match cli.command {
        Sub::Publish(a) => report("crate-index", publish(&a), |l| l),
        Sub::Apply(a) => report("crate-index apply", apply_expected(&a), |v| {
            format!("{} entered\n{}", v.len(), v.join("\n"))
        }),
        Sub::Semver(a) => report(
            "crate-index semver",
            if a.semver_checks.is_none() {
                Err(anyhow::anyhow!("--semver-checks is required here"))
            } else {
                gate(&a)
            },
            |o| o.line(&a.package),
        ),
        Sub::LibraryPlan(a) => match library_plan(&a) {
            Ok(v) => {
                println!("{v}");
                0
            }
            Err(e) => {
                println!("{e:#}");
                1
            }
        },
        Sub::Lock(a) => report("crate-index lock", lock(&a), |l| l),
        Sub::Yank(a) => report("crate-index yank", yank(&a), |l| l),
        Sub::CheckIndexLines(a) => report("crate-index check-index-lines", check_lines(&a), |l| l),
        Sub::Wait(a) => report("crate-index wait", wait(&a), |()| "in the index".into()),
        Sub::Scan(a) => match scan(&a) {
            Ok(r) => {
                for n in &r.notes {
                    println!("note {n}");
                }
                println!("entries={}", r.entries);
                if let Some(e) = r.error {
                    println!("RED crate-index scan: {e}");
                    1
                } else {
                    println!("GREEN crate-index scan: {} crate(s) planned", r.entries);
                    0
                }
            }
            Err(e) => {
                println!("RED crate-index scan: {e:#}");
                1
            }
        },
    }
}
