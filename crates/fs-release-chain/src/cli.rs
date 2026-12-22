//! Pattern: Facade (command line in, one run out: builds the context from the arguments and prints the one-line result).

use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::{Parser, Subcommand};

use crate::args::Common;
use crate::audit::AUDIT_LOG;
use crate::chain::Chain;
use crate::ctx::{Ctx, Target, Timing, MIN_POLL};
use crate::ledger::Ledger;
use crate::meta::Reach;
pub use crate::origin::check_slug;
use crate::origin::{configured_slug, now_secs};
use crate::outcome::Outcome;
use crate::runner::{self, Call};
use crate::sys::{Cmd, Runner, SystemClock, SystemRunner};

/// The shared build slots (builds only run through this script).
const BUILD_SLOT: &str = "/srv/FreeSynergy/.scratch/build-slot.sh";

#[derive(Parser)]
#[command(
    name = "fs-release-chain",
    version,
    about = "The release chain as one command: DONE, HALT or RED in one line"
)]
struct Cli {
    #[command(subcommand)]
    command: Sub,
}

#[derive(Subcommand)]
enum Sub {
    /// Run the whole chain from the chain file; stops at the first halt or red. Run again to go on.
    Run(Common),
    /// Fast-forward `main` to the reviewed head, no tag: head-ff, identity, approval, all-green, merge-ff, all-green on main.
    Ff(Common),
    /// Fast-forward and tag: the `ff` steps, then version, first-tag, tag, ls-remote-proof and release-read.
    #[command(alias = "ff-und-tag")]
    FfAndTag(Common),
    /// Run one command of the chain (gates, push, wait-ci, ...).
    Step {
        name: String,
        #[command(flatten)]
        common: Common,
    },
    /// Print the 13 steps of the build workflow for a real branch (done, running, waits for, red) and the percent done, read only. Fetches remote refs (heads of unreviewed/* and the base) into the clone in --repo-dir.
    Status {
        /// The repo (name or owner/name) the clone in `--repo-dir` has to be.
        repo: String,
        /// The branch on the remote to look at.
        #[arg(value_name = "BRANCH")]
        wanted: String,
        /// The language of the words file.
        #[arg(long, default_value = "en")]
        language: String,
        /// Print the generated markdown checklist page instead of the text.
        #[arg(long)]
        markdown: bool,
        #[command(flatten)]
        common: Common,
    },
    /// Wait for the CI runs of ONE head (`--head` the FULL sha): many askers share one loop and the reader's cache; green 0, red 1, halt 10.
    Wait {
        #[command(flatten)]
        common: Common,
    },
    /// The runs of the build workflow: start, note, list, show (the interim file store of BW-3).
    Runs(crate::runs::RunsArgs),
    /// List the facts that belong to no run (unreviewed branches, verdict rows); read only, a warning, exit code 0.
    Observer(crate::observer::ObserverArgs),
    /// Dispatch the channel publish of the package repository (the WHOLE list of repos, never a part): facts first, then ONE workflow run; `--dry-run` dispatches nothing.
    Publish(crate::publish::PublishArgs),
    /// The GitHub budget left (free read) and what the sessions asked in the last two hours (hit / network / refused).
    Budget,
    /// List the commands with risk and reach.
    List,
    /// Check the chain file against the commands in the program.
    Verify {
        #[arg(long, default_value = "chains/release.chain.yaml")]
        chain: PathBuf,
    },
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
        Sub::List => crate::cli_list::list(),
        Sub::Budget => crate::budget::print(),
        Sub::Wait { common } => crate::wait::run(&common),
        Sub::Status {
            repo,
            wanted,
            language,
            markdown,
            common,
        } => crate::status::run::print(&crate::status::run::Request {
            common: &common,
            repo: &repo,
            branch: &wanted,
            language: &language,
            markdown,
        }),
        Sub::Verify { chain } => crate::cli_list::verify(&chain),
        Sub::Runs(args) => crate::runs::run(&args),
        Sub::Observer(args) => crate::observer::run(&args),
        Sub::Publish(args) => crate::publish::run(&args),
        Sub::Run(c) => go(&c, None),
        Sub::Ff(c) => go_file(c, "chains/ff.chain.yaml"),
        Sub::FfAndTag(c) => go_file(c, "chains/ff-and-tag.chain.yaml"),
        Sub::Step { name, common } => go(&common, Some(name)),
    }
}

/// Production: the shared build-slot script in front of the gates, nothing else. Test mode: the given fake.
fn wrapper(c: &Common) -> Vec<String> {
    match &c.fake_wrap {
        Some(w) => w.split_whitespace().map(str::to_string).collect(),
        None if Path::new(BUILD_SLOT).is_file() => vec![BUILD_SLOT.to_string()],
        None => vec![],
    }
}

pub(crate) fn build_target(c: &Common, runner: &dyn Runner) -> Result<Target, String> {
    if let Some(s) = &c.slug {
        crate::slug::validate(s)?;
    }
    let git = |args: &[&str]| -> Result<String, String> {
        let cmd = Cmd {
            program: "git".into(),
            args: args.iter().map(|a| (*a).into()).collect(),
            cwd: Some(c.repo_dir.clone()),
            ..Cmd::default()
        };
        let o = runner.run(&cmd).map_err(|e| e.to_string())?;
        if o.ok() {
            Ok(o.stdout.trim().to_string())
        } else {
            Err(o.first_error())
        }
    };
    let branch = match &c.branch {
        Some(b) => b.clone(),
        None => git(&["symbolic-ref", "--short", "HEAD"])?,
    };
    let origin = configured_slug(runner, &c.repo_dir)?;
    let slug = match &c.slug {
        Some(given) => {
            crate::slug::validate(given)?;
            if !given.eq_ignore_ascii_case(&origin) {
                return Err(format!("--slug {given} but origin is {origin}"));
            }
            origin
        }
        None => origin,
    };
    crate::slug::validate(&slug)?;
    crate::slug::validate(&c.catalog_slug)?;
    let state_dir = match &c.state_dir {
        Some(d) => d.clone(),
        None => PathBuf::from(git(&["rev-parse", "--absolute-git-dir"])?).join("fs-release-chain"),
    };
    Ok(Target {
        repo_dir: c.repo_dir.clone(),
        slug,
        branch,
        base: c.base.clone(),
        version: c.version.clone(),
        release_dir: c.release_dir.clone(),
        catalog_dir: c.catalog.clone(),
        catalog_slug: c.catalog_slug.clone(),
        verdict: c.verdict.clone(),
        run_id: c.run_id.clone(),
        runner_dir: PathBuf::from(crate::approval::RUNNER_DIR),
        head: c.head.clone(),
        first_chain_ok: c.first_chain_ok,
        now_secs: now_secs(),
        audit_log: PathBuf::from(AUDIT_LOG),
        fake: c.fake_wrap.is_some(),
        state_dir,
        prerelease: !c.full_release,
        wrapper: wrapper(c),
    })
}

/// A landing chain by its file in the release checkout (`--chain` still wins).
fn go_file(mut c: Common, file: &str) -> i32 {
    if c.chain.is_none() {
        c.chain = Some(c.release_dir.join(file));
    }
    go(&c, None)
}

/// The paths the steps hand to scripts that run with ANOTHER working directory (the identity script runs with the repo as cwd) are made
/// absolute here, once: a relative `--release-dir` or `--chain` used to fail late with "no such file" inside a step.
fn absolute(c: &Common) -> Common {
    let mut c = c.clone();
    let full = |p: &PathBuf| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
    c.release_dir = full(&c.release_dir);
    c.repo_dir = full(&c.repo_dir);
    c.chain = c.chain.as_ref().map(full);
    c
}

fn go(c: &Common, one: Option<String>) -> i32 {
    let c = &absolute(c);
    let runner = SystemRunner::default();
    let clock = SystemClock::new();
    let outcome = start(c, one, &runner, &clock);
    let kind = format!("verdict-kind={}", c.verdict_kind);
    println!("{}", outcome.0.line_with(&kind));
    if let Some(line) = &outcome.2 {
        println!("audit: {line}");
    }
    if let Some(log) = outcome.1 {
        println!("log: {}", log.display());
        if let Some(block) = crate::evidence::block(&Ledger::from_path(&log)) {
            print!("{block}");
        }
    }
    outcome.0.code()
}

/// The commands that land a head and never tag or release: a chain made only of these needs no `--version`.
const NO_VERSION: [&str; 7] = [
    "head-ff",
    "identity",
    "approval",
    "all-green",
    "all-green-main",
    "full-run",
    "merge-ff",
];

fn calls_of(c: &Common, one: Option<String>) -> Result<Vec<Call>, String> {
    if let Some(n) = one {
        return Ok(vec![Call::named(&n)]);
    }
    let file = c
        .chain
        .clone()
        .unwrap_or_else(|| c.release_dir.join("chains/release.chain.yaml"));
    let calls = Chain::load(&file)?.calls();
    let needs_version = calls
        .iter()
        .any(|k| !NO_VERSION.contains(&k.command.as_str()));
    if needs_version && c.version.is_empty() {
        let step = calls
            .iter()
            .find(|k| !NO_VERSION.contains(&k.command.as_str()))
            .map_or("?", |k| k.command.as_str());
        return Err(format!(
            "--version is needed: the chain {} has the step `{step}` that tags or releases ",
            file.display()
        ));
    }
    Ok(calls)
}

fn start(
    c: &Common,
    one: Option<String>,
    runner: &SystemRunner,
    clock: &SystemClock,
) -> (Outcome, Option<PathBuf>, Option<String>) {
    let red = |line: String| {
        (
            Outcome::Red {
                step: "setup".into(),
                line,
            },
            None,
            None,
        )
    };
    let Some(reach) = Reach::parse(&c.reach) else {
        return red(format!("--reach {}: use local, shared or public", c.reach));
    };
    let target = match build_target(c, runner) {
        Ok(t) => t,
        Err(e) => return red(e),
    };
    let names = match calls_of(c, one) {
        Ok(list) => list,
        Err(e) => return red(e),
    };
    let mut timing = Timing::standard();
    timing.poll = Duration::from_secs(c.poll_secs).max(MIN_POLL);
    let label = if target.version.is_empty() {
        "ff"
    } else {
        &target.version
    };
    let ledger = Ledger::new(&target.state_dir, label);
    let path = ledger.path().to_path_buf();
    let mut ctx = Ctx::new(target, reach, timing, runner, clock);
    ctx.verdict_kind.clone_from(&c.verdict_kind);
    ctx.acks.clone_from(&c.acks);
    // the real run reads GitHub through the counted, cached reader; the test mode (a fake wrapper) keeps the plain `gh` calls
    if !ctx.target.fake {
        ctx.reader = crate::reader::setup().ok();
    }
    let outcome = runner::execute_calls(&ctx, &ledger, &names);
    let audit = ctx.audit.borrow().last().cloned();
    (outcome, Some(path), audit)
}
