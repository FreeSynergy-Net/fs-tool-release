//! Pattern: Facade (command line in, one run out: `lift` prints the report path and the verdict, the flow commands print one line).

use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand};
use fs_release_chain::approval::{self, DEFAULT_KIND};
use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Outcome;
use fs_release_chain::sys::{SystemClock, SystemRunner};

use crate::flow;
use crate::lift::{self, LiftOpts};
use crate::task::{run_all, NOT_RUN};

#[derive(Parser)]
#[command(
    name = "fs-release",
    version,
    about = "Lift a program onto new tags and walk it through review, tag and push"
)]
struct Cli {
    #[command(subcommand)]
    command: Sub,
}

#[derive(Subcommand)]
enum Sub {
    /// Lift dependencies, regenerate the lock, run lock gate, fmt, clippy pedantic, rules, tests; write the report.
    Lift(LiftArgs),
    /// Write the review request for Opus (needs a green lift report for the head).
    ReviewRequest(StepArgs),
    /// Set the local tag (needs the approval of the head).
    Tag(StepArgs),
    /// Push branch (--reach shared) and tag (--reach public); needs the approval and the pre-approved list.
    Push(StepArgs),
    /// After the Pre-release: start bump.yml of the catalog (--reach public); needs the approval and the pre-approved list.
    Bump(StepArgs),
    /// Every `cargo install` / `cargo binstall` / install-action line in `.github/` and `actions/` pins an exact version and uses --locked (rc 1 = a line to fix).
    CheckCiTools {
        /// The checkout to scan.
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// The cancel rule (template K1) in the callers check.yml, windows.yml and semver.yml of a checkout: report, or `--write` (rc 1 = a caller differs).
    CiCancel(crate::ci_cancel::CiCancelArgs),
    /// The platform rows of data/platforms.toml: the matrix of the plan job (`--print-matrix`) and the required check names (`--required-checks [--have FILE]`, rc 1 = they differ).
    Platforms(crate::platforms::PlatformsArgs),
    CheckNeutral(crate::neutral::NeutralArgs),
    PlatformCheck(crate::platform_check::PlatformArgs),
<<<<<<< HEAD
    PlatformAll(crate::platform_all::PlatformAllArgs),
=======
    RepoInit(crate::repo_init::RepoInitArgs),
>>>>>>> ab1d6ce8 (repo-init: the CI callers of a new repo, from the embedded examples, pinned (never hand-copied); cards of the index wait)
    /// Chain gate: the code reached through the self-pins (release.yml -> _release-publish.yml -> publish-release ...) equals the code at the start head, except the pins (rc 1 = red, 2 = bad input).
    CheckPinChain(crate::pin_chain::PinChainArgs),
    /// `JA am <SHA>` only with the proof of the runner (cost-log row, run record, byte-equal report); rc 1 = refused (hand-written verdict).
    CheckApproval(crate::approval::cmd::ApprovalArgs),
    /// The source gates: one version and one source per own crate (registry), no git dependency on an own repo in a library, no committed patch onto a neighbour (default mode warn).
    CheckSources(crate::sources::SourcesArgs),
    /// The gate `program-code`: a program repo holds no code (no Rust, no Cargo file); the old stock is held by a list that may only shrink (rc 1 = a finding, 2 = bad input).
    CheckProgramCode(crate::program_code::ProgramCodeArgs),
    /// The gate `english-names`: no German word in file names, step ids, call targets, input keys and Rust item names; the old stock is a baseline that may only shrink (rc 1 = a finding, 2 = bad input).
    CheckEnglishNames(crate::english_names::EnglishNamesArgs),
    /// The gate `crate-names`: a crate name carries a keyword, a bare `fs-<name>` only in a program repo, an old crate name of the name wave is not used again; the old stock is a baseline that may only shrink (rc 1 = a finding, 2 = bad input).
    CheckCrateNames(crate::crate_names::CrateNamesArgs),
    /// The gate `pointers`: every published row of the rename map for this repo has its generated pointer member, equal to the tool output (`--write` produces it; rc 1 = a finding, 2 = bad input).
    CheckPointers(crate::pointers::PointersArgs),
    /// Architecture tests (CLAUDE.md section 7a) over the sources of a checkout.
    Gate(crate::gate::GateArgs),
    /// Pack the .mf2 texts of a program: pair check de/en, one catalog per language, the manifest and the date data blob (workflow module-new; the same command locally and in CI).
    PackTexts(crate::texts_pack::TextsPackArgs),
    /// Fold the .mf2 pairs of a module into one file of AS2 text objects (one `fs:Text` per id, all languages inside); the check of pack-texts runs first (CUT-text-objects 3.7).
    TextsFold(crate::texts_fold::TextsFoldArgs),
    /// Owner swap in GitHub addresses: stock, replace, after, caller (workflow address-change).
    Address(crate::address::cmd::AddressArgs),
    /// lift --commit, review-request, tag, push, bump in one run; halts until the approval and the Pre-release exist, run again to go on.
    Flow {
        #[command(flatten)]
        lift: LiftArgs,
        #[command(flatten)]
        flow: FlowArgs,
    },
}

#[derive(Args, Clone)]
struct LiftArgs {
    /// Worktree of the repo.
    repo: PathBuf,
    /// Tag of fs-components, `vX.Y.Z`.
    #[arg(long)]
    components: Option<String>,
    /// Tag of fs-interfaces, `vX.Y.Z` (the same as `--repo fs-interfaces=vX.Y.Z`).
    #[arg(long)]
    interfaces: Option<String>,
    /// Tag of fs-types, `vX.Y.Z` (the same as `--repo fs-types=vX.Y.Z`): the dependency also moves from the repo fs-interfaces to the repo fs-types.
    #[arg(long)]
    types: Option<String>,
    /// A library and its tag, `NAME=vX.Y.Z`, repeatable: fs-components, fs-interfaces, fs-types, fs-objects, fs-rpc, fs-jscalendar.
    #[arg(long = "repo", value_name = "NAME=TAG")]
    repos: Vec<String>,
    /// Use the real tags on GitHub instead of the local-tags git config.
    #[arg(long)]
    online: bool,
    /// Commit the changed Cargo.toml files after green steps (the flow does).
    #[arg(long)]
    commit: bool,
    /// The fs-release checkout (scripts, `RUST_VERSION`).
    #[arg(long, default_value = ".")]
    release_dir: PathBuf,
    /// Throw-away git config for local tags.
    #[arg(long, default_value = lift::LOCAL_TAGS)]
    git_config: PathBuf,
}

#[derive(Args, Clone)]
struct StepArgs {
    /// Worktree of the repo.
    repo: PathBuf,
    /// The fs-release checkout (pre-approved list).
    #[arg(long, default_value = ".")]
    release_dir: PathBuf,
    #[command(flatten)]
    flow: FlowArgs,
}

#[derive(Args, Clone)]
struct FlowArgs {
    /// Release version without `v` (0.0.9).
    #[arg(long)]
    version: String,
    #[arg(long, default_value = "main")]
    base: String,
    /// Highest reach: local, shared or public.
    #[arg(long, default_value = "local")]
    reach: String,
    /// The review verdict file (first line `JA am <sha>`). There is no `--run-id` here: the runner kind halts in this
    /// command, only a kind without a run (`session-unproven`) can use the file.
    #[arg(long)]
    verdict: Option<PathBuf>,
    /// The kind of verdict `--verdict` is; only this kind is asked, an unknown one is RED. `session-unproven` proves nothing
    /// about its writer and reaches `shared` at most (a branch, never the tag, never the catalog).
    #[arg(long, default_value = DEFAULT_KIND)]
    verdict_kind: String,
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
        Sub::Lift(a) => lift_cmd(&a),
        Sub::Address(a) => crate::address::cmd::run(&a),
        Sub::PackTexts(a) => crate::texts_pack::run(&a),
        Sub::TextsFold(a) => crate::texts_fold::run(&a),
        Sub::ReviewRequest(s) => one(&s, 0),
        Sub::Tag(s) => one(&s, 1),
        Sub::Push(s) => one(&s, 2),
        Sub::Bump(s) => one(&s, 3),
        Sub::Flow { lift, flow } => full(&lift, &flow),
        Sub::CheckCiTools { dir } => crate::ci_tools::run(&dir),
        Sub::CiCancel(a) => crate::ci_cancel::run(&a),
        Sub::Platforms(a) => crate::platforms::run(&a),
        Sub::CheckNeutral(a) => crate::neutral::run(&a),
        Sub::PlatformCheck(a) => crate::platform_check::run(&a),
<<<<<<< HEAD
        Sub::PlatformAll(a) => crate::platform_all::run(&a),
=======
        Sub::RepoInit(a) => crate::repo_init::run(&a),
>>>>>>> ab1d6ce8 (repo-init: the CI callers of a new repo, from the embedded examples, pinned (never hand-copied); cards of the index wait)
        Sub::CheckPinChain(a) => crate::pin_chain::run(&a),
        Sub::CheckApproval(a) => crate::approval::cmd::run(&a),
        Sub::CheckSources(a) => crate::sources::run(&a),
        Sub::CheckProgramCode(a) => crate::program_code::run(&a),
        Sub::CheckEnglishNames(a) => crate::english_names::run(&a),
        Sub::CheckCrateNames(a) => crate::crate_names::run(&a),
        Sub::CheckPointers(a) => crate::pointers::run(&a),
        Sub::Gate(a) => crate::gate::run(&a),
    }
}

fn opts(a: &LiftArgs) -> Result<LiftOpts, String> {
    let mut o = LiftOpts::new(a.repo.clone(), a.release_dir.clone());
    for (name, tag) in [
        ("fs-components", &a.components),
        ("fs-interfaces", &a.interfaces),
        ("fs-types", &a.types),
    ] {
        if let Some(t) = tag {
            o.set_lib(name, t)?;
        }
    }
    for r in &a.repos {
        o.set_lib_arg(r)?;
    }
    o.online = a.online;
    o.commit = a.commit;
    o.git_config.clone_from(&a.git_config);
    Ok(o)
}

fn lift_cmd(a: &LiftArgs) -> i32 {
    let o = match opts(a) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("fs-release lift: {e}");
            return 2;
        }
    };
    let (rep, code) = lift::run(&o, &SystemRunner::default());
    let red: Vec<String> = rep
        .steps
        .iter()
        .filter(|s| s.status == "red")
        .map(|s| format!("{}: {}", s.name, s.first_error.as_deref().unwrap_or("")))
        .collect();
    println!(
        "{} lift {} {:.0}s report {}/lift-report.md",
        if rep.ok { "GREEN" } else { "RED" },
        rep.repo,
        rep.secs,
        o.report_dir().display()
    );
    for r in red {
        println!("  {r}");
    }
    for s in rep
        .steps
        .iter()
        .filter(|s| s.status == "skipped" && s.detail != NOT_RUN)
    {
        println!("  WARNING {} skipped: {}", s.name, s.detail);
    }
    code
}

fn with_ctx(
    f: &FlowArgs,
    dir: &Path,
    release_dir: &Path,
    body: impl FnOnce(&Ctx) -> Outcome,
) -> i32 {
    let runner = SystemRunner::default();
    let clock = SystemClock::new();
    let kind = format!("verdict-kind={}", f.verdict_kind);
    let line = |o: Outcome| {
        println!("{}", o.line_with(&kind));
        o.code()
    };
    let red = |why: String| {
        line(Outcome::Red {
            step: "setup".into(),
            line: why,
        })
    };
    let Some(reach) = Reach::parse(&f.reach) else {
        return red(format!("--reach {}: use local, shared or public", f.reach));
    };
    if let Err(stop) = approval::known(&f.verdict_kind, false) {
        return line(Outcome::from_stop("setup", stop));
    }
    let mut target = match flow::build_target(&runner, dir, release_dir, &f.version, &f.base, None)
    {
        Ok(t) => t,
        Err(e) => return red(e),
    };
    target.verdict.clone_from(&f.verdict);
    let mut ctx = Ctx::new(target, reach, Timing::standard(), &runner, &clock);
    ctx.verdict_kind.clone_from(&f.verdict_kind);
    line(body(&ctx))
}

/// `which`: 0 review-request, 1 tag, 2 push, 3 bump (the one step, with all that must hold before it).
fn one(s: &StepArgs, which: usize) -> i32 {
    with_ctx(&s.flow, &s.repo, &s.release_dir, |ctx| {
        let mut all = flow::tasks();
        let list = vec![all.remove(which)];
        let (records, first) = run_all(&list, ctx);
        match first {
            None => Outcome::Done {
                summary: records[0].detail.clone(),
            },
            Some((name, stop)) => Outcome::from_stop(&name, stop),
        }
    })
}

fn full(l: &LiftArgs, f: &FlowArgs) -> i32 {
    let mut a = l.clone();
    a.commit = true;
    let o = match opts(&a) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("fs-release flow: {e}");
            return 2;
        }
    };
    with_ctx(f, &l.repo, &l.release_dir, |ctx| {
        flow::run(&o, ctx, &SystemRunner::default())
    })
}
