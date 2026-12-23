//! Pattern: Command – `fs-release-chain observer --repo-dir <clone>`: reads the runs, the remote branches and the verdict rows,
//! lists what belongs to no run (read only, a warning, exit code 0), then `N findings`.

use std::fs;

use clap::Args;

use crate::approval::rows::table;
use crate::args::Common;
use crate::cli::build_target;
use crate::ctx::{Ctx, Timing};
use crate::git;
use crate::meta::Reach;
use crate::observer::{findings, parse_heads, Finding, OldStock, Sighting};
use crate::runs::{FileRunStore, RunError, RunRules, RunStore};
use crate::status::run::WORDS_FILE;
use crate::status::words::Words;
use fs_tool_sys::sys::{SystemClock, SystemRunner};

/// The arguments of `observer`.
#[derive(Args)]
pub struct ObserverArgs {
    /// The language of the words file.
    #[arg(long, default_value = "en")]
    pub language: String,
    #[command(flatten)]
    pub common: Common,
}

/// Runs the observer; the exit code is 0 whenever it could read (findings are warnings), 1 when it could not.
#[must_use]
pub fn run(args: &ObserverArgs) -> i32 {
    let release = &args.common.release_dir;
    let words = match Words::load(&release.join(WORDS_FILE), &args.language) {
        Ok(w) => w,
        Err(e) => {
            println!("RED observer {e}");
            return 1;
        }
    };
    match look(args) {
        Ok(found) => {
            for f in &found {
                println!("{}", f.say(&words));
            }
            println!(
                "{}",
                words.fill("observer.count", &[&found.len().to_string()])
            );
            0
        }
        Err(e) => {
            println!("RED observer {}", e.say(&words));
            1
        }
    }
}

fn stop(e: fs_tool_sys::outcome::Stop) -> RunError {
    use fs_tool_sys::outcome::Stop;
    match e {
        Stop::Red { line } | Stop::Halt { needs: line, .. } => RunError::new("err.read", &[&line]),
    }
}

fn look(args: &ObserverArgs) -> Result<Vec<Finding>, RunError> {
    let runner = SystemRunner::default();
    let clock = SystemClock::new();
    let target =
        build_target(&args.common, &runner).map_err(|e| RunError::new("err.read", &[&e]))?;
    let rules = RunRules::load(&target.release_dir)?;
    let runs = FileRunStore::new(rules.dir_for(args.common.runs_dir.as_deref())).all()?;
    let old = OldStock::load(&target.release_dir)?;
    let slug = target.slug.clone();
    let (dir, base) = (target.repo_dir.clone(), target.base.clone());
    let verdict = target.verdict.clone();
    let ctx = Ctx::new(target, Reach::Local, Timing::standard(), &runner, &clock);
    let listed = git::out(
        &ctx,
        &dir,
        &["ls-remote", "--heads", "origin", "refs/heads/unreviewed/*"],
    )
    .map_err(stop)?;
    let heads = parse_heads(&listed);
    let rows = match verdict {
        Some(file) => table(&fs::read_to_string(&file).map_err(|e| {
            RunError::new("err.io", &[&file.display().to_string(), &e.to_string()])
        })?),
        None => Vec::new(),
    };
    let base_head = git::remote_branch(&ctx, &dir, &base).map_err(stop)?;
    let landed = |head: &str| {
        base_head
            .as_deref()
            .is_some_and(|b| git::is_ancestor(&ctx, &dir, head, b).unwrap_or(false))
    };
    Ok(findings(&Sighting {
        repo: &slug,
        runs: &runs,
        heads: &heads,
        rows: &rows,
        old: &old,
        landed: &landed,
    }))
}
