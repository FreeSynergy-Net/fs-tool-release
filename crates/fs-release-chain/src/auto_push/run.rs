//! Pattern: Facade – the command line of `auto-push`: reads the verdict file and the go file, decides every candidate and prints one line each (`READY` or `STOP <step>: <why>`), then a summary line. The
//! exit code is 0 when the report could be made (a stop is a normal answer), 2 when it could not.

use std::fs;
use std::path::PathBuf;

use clap::{Args, Parser};

use super::candidates::newest_per_repo;
use super::candidates::Candidate;
use super::gather::{facts, late, Unanswered};
use super::go::{Go, GO_FILE};
use super::plan::{decide, pre, Decision};
use crate::approval::rows::table;
use crate::args::Common;
use crate::ctx::{Ctx, Timing};
use fs_tool_sys::sys::{SystemClock, SystemRunner};

/// The verdict file all advisors write their rows into.
const VERDICTS: &str = "/srv/FreeSynergy/.scratch/fable/release/VERDICTS-2026-12-09.md";
const STATE: &str = "/srv/FreeSynergy/.scratch/auto-push/state";
const UPDATE_LOG: &str = "/srv/FreeSynergy/.scratch/auto-push/updates.log";

/// Land the newest rowed head of every repo (push + ff, never a tag): decide each head by the hard stops and print one line each. Only `--dry-run` exists today.
#[derive(Args, Clone)]
pub struct AutoArgs {
    /// Decide and print only; nothing is pushed. The live mode is not built yet, so this flag is required.
    #[arg(long)]
    pub dry_run: bool,
    /// The verdict file with the advisor rows.
    #[arg(long, default_value = VERDICTS)]
    pub verdict: PathBuf,
    /// The go file of the strategy.
    #[arg(long, default_value = GO_FILE)]
    pub go_file: PathBuf,
    /// The release checkout (the data files, the scripts).
    #[arg(long, default_value = ".")]
    pub release_dir: PathBuf,
    /// The own log of the ref updates this tool made (`<UTC time> <repo> <ref> <sha>`).
    #[arg(long, default_value = UPDATE_LOG)]
    pub update_log: PathBuf,
    /// Where the run files go.
    #[arg(long, default_value = STATE)]
    pub state_dir: PathBuf,
    /// Only this repo (name without owner).
    #[arg(long)]
    pub only: Option<String>,
}

#[derive(Parser)]
struct Wrapper {
    #[command(flatten)]
    common: Common,
}

fn common_for(
    a: &AutoArgs,
    dir: &std::path::Path,
    branch: Option<&str>,
    head: &str,
) -> Result<Common, String> {
    let mut words = vec![
        "x".to_string(),
        "--repo-dir".into(),
        dir.display().to_string(),
        "--head".into(),
        head.into(),
        "--verdict".into(),
        a.verdict.display().to_string(),
        "--verdict-kind".into(),
        "advisor-rows-unproven".into(),
        "--release-dir".into(),
        a.release_dir.display().to_string(),
        "--state-dir".into(),
        a.state_dir.display().to_string(),
        "--reach".into(),
        "shared".into(),
    ];
    if let Some(b) = branch {
        words.push("--branch".into());
        words.push(b.into());
    }
    Wrapper::try_parse_from(words)
        .map(|w| w.common)
        .map_err(|e| e.to_string())
}

/// Runs the command and returns the exit code.
#[must_use]
pub fn run(a: &AutoArgs) -> i32 {
    if !a.dry_run {
        println!("auto-push: the live mode is not built yet; run with --dry-run");
        return 2;
    }
    let Ok(text) = fs::read_to_string(&a.verdict) else {
        println!(
            "auto-push: the verdict file {} cannot be read",
            a.verdict.display()
        );
        return 2;
    };
    let rows = table(&text);
    let go = fs::read_to_string(&a.go_file)
        .map_err(|e| e.to_string())
        .and_then(|t| Go::parse(&t))
        .unwrap_or_else(|e| {
            println!("go: {e}: nothing is covered");
            Go::default()
        });
    let runner = SystemRunner::default();
    let clock = SystemClock::new();
    let (mut ready, mut stopped) = (0, 0);
    for c in newest_per_repo(&rows)
        .iter()
        .filter(|c| a.only.as_deref().is_none_or(|o| o == c.repo))
    {
        let now = crate::origin::now_secs();
        let decision = pre(c, &go, now).unwrap_or_else(|| staged(a, c, &go, &runner, &clock));
        let short = &c.head[..8.min(c.head.len())];
        match decision {
            Decision::Ready => {
                ready += 1;
                println!(
                    "READY {} {short} (branch {}, rows from {:?})",
                    c.repo,
                    c.branch.as_deref().unwrap_or("?"),
                    c.advisors
                );
            }
            Decision::Stop { step, why } => {
                stopped += 1;
                println!("STOP {step}: {} {short}: {why}", c.repo);
            }
        }
    }
    println!("auto-push dry run: {ready} ready, {stopped} stopped, nothing changed");
    0
}

/// The decision of a head that passed `pre`: the git facts first and the expensive ones (identity, limit, CI) only when the early checks hold.
fn staged(
    a: &AutoArgs,
    c: &Candidate,
    go: &Go,
    runner: &SystemRunner,
    clock: &SystemClock,
) -> Decision {
    let ask = || -> Result<Decision, Unanswered> {
        let dir = c.dir.as_deref().ok_or(Unanswered {
            step: "head",
            why: "the row names no worktree for the head".into(),
        })?;
        let common = common_for(a, dir, c.branch.as_deref(), &c.head).map_err(|e| Unanswered {
            step: "setup",
            why: e,
        })?;
        let target = crate::cli::build_target(&common, runner).map_err(|e| Unanswered {
            step: "setup",
            why: e,
        })?;
        let ctx = Ctx::new(
            target,
            crate::meta::Reach::Shared,
            Timing::standard(),
            runner,
            clock,
        );
        let mut f = facts(&ctx, c, &a.release_dir)?;
        let early = decide(c, &f, go);
        if early != Decision::Ready {
            return Ok(early);
        }
        late(&ctx, c, &mut f, &a.release_dir, &a.update_log, &a.state_dir)?;
        Ok(decide(c, &f, go))
    };
    ask().unwrap_or_else(|u| Decision::Stop {
        step: u.step,
        why: u.why,
    })
}
