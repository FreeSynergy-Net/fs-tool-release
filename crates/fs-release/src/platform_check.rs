//! Pattern: Strategy (one [`Platform`] object per target says which C toolchain its check needs; a new target is a new object in [`PLATFORMS`]).
//!
//! `fs-release platform-check [dir] --target T` (reusable workflow `_platform-check.yml`): for each crate on its own the steps `data/platform-targets.toml` lists for T (`cargo check`, or `clippy` then `test`), one table per step.
//! Information only: a crate that does not compile is a row and rc 0. rc 1 means something could NOT RUN; such a row is never shown as green.
//!
//! `--hold` is the same check over the crates of `data/ios-green.toml` for the calling repo, without an SDK ([`LINUX_ONLY`]); there every row that is not green is rc 1.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use fs_release_chain::sys::{strip_ansi, Clock, Cmd, Out, Runner};

mod cmd;
pub mod hold;
mod platforms;
pub mod targets;

pub use cmd::{run, PlatformArgs};
pub use platforms::{Platform, LINUX_ONLY, PLATFORMS};

/// The one lock rule of the gates (library without a tracked lock: no `--locked`), run as it is, never copied.
const LOCK_RULE: &str = include_str!("../../../scripts/lock-mode.sh");
/// The row that stands for every crate when the check could not start at all.
const ALL: &str = "(all crates)";

/// What the check says about one crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Green,
    /// The crate does not compile: the first error line. Information, not red.
    Error(String),
    /// The check itself could not run: the reason. Red.
    NotRun(String),
}

/// One row of the table: crate and verdict.
pub type Row = (String, Verdict);

/// What to check.
pub struct Request {
    pub root: PathBuf,
    pub target: String,
    /// The cargo subcommand run for each crate: `check`, `clippy` or `test` (`data/platform-targets.toml` lists them per target).
    pub step: String,
    /// The targets this run knows and what each needs: [`PLATFORMS`] or [`LINUX_ONLY`].
    pub platforms: &'static [&'static dyn Platform],
    /// Empty = every member of the workspace.
    pub packages: Vec<String>,
    pub ndk: Option<PathBuf>,
    /// No further crate is started after this; the rest is NOT RUN.
    pub time_limit: Duration,
}

fn command(program: &str, args: &[&str], cwd: Option<&Path>, env: &[(String, String)]) -> Cmd {
    Cmd {
        program: program.into(),
        args: args.iter().map(ToString::to_string).collect(),
        cwd: cwd.map(Path::to_path_buf),
        env: env.to_vec(),
    }
}

/// Runs a call that the check cannot do without.
fn needed(run: &dyn Runner, c: &Cmd, what: &str) -> Result<Out, String> {
    match run.run(c) {
        Ok(o) if o.ok() => Ok(o),
        Ok(o) => Err(format!("{what} failed: {}", first_error(&o))),
        Err(e) => Err(format!("{what} could not start: {e}")),
    }
}

/// The first compiler or cargo error line (warnings that only mention the word do not count).
fn first_error(o: &Out) -> String {
    let all = strip_ansi(&format!("{}\n{}", o.stderr, o.stdout));
    let hit = all.lines().map(str::trim).find(|l| {
        (l.starts_with("test ") && l.ends_with("FAILED"))
            || l.starts_with("error:")
            || l.starts_with("error[")
            || l.contains(": error:")
            || l.contains(": error[")
    });
    hit.map_or_else(|| o.first_error(), ToString::to_string)
}

struct Setup {
    env: Vec<(String, String)>,
    locked: Vec<&'static str>,
    members: Vec<String>,
}

fn prepare(req: &Request, run: &dyn Runner) -> Result<Setup, String> {
    let target = req.target.as_str();
    let platform = req
        .platforms
        .iter()
        .find(|p| p.target() == target)
        .ok_or_else(|| format!("no platform rule for {target}"))?;
    let root = Some(req.root.as_path());
    let libdir = needed(
        run,
        &command(
            "rustc",
            &["--print", "target-libdir", "--target", target],
            root,
            &[],
        ),
        "rustc",
    )?;
    let has_core = fs::read_dir(libdir.stdout.trim()).is_ok_and(|d| {
        d.flatten()
            .any(|f| f.file_name().to_string_lossy().starts_with("libcore-"))
    });
    if !has_core {
        return Err(format!("the Rust target {target} is not installed"));
    }
    let env = platform.environment(run, req.ndk.as_deref())?;
    let dir = req.root.display().to_string();
    let rule = run.run(&command(
        "bash",
        &["-c", LOCK_RULE, "lock-mode", &dir],
        root,
        &[],
    ));
    let library = rule.is_ok_and(|o| o.ok() && o.stdout.trim() == "library");
    let locked = if library { vec![] } else { vec!["--locked"] };
    let meta = needed(
        run,
        &command(
            "cargo",
            &["metadata", "--no-deps", "--format-version", "1"],
            root,
            &env,
        ),
        "cargo metadata",
    )?;
    let json: serde_json::Value =
        serde_json::from_str(&meta.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let mut members: Vec<String> = json["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["name"].as_str().map(ToString::to_string))
        .collect();
    members.sort();
    let mut fetch = vec!["fetch", "--target", target];
    fetch.extend(&locked);
    needed(run, &command("cargo", &fetch, root, &env), "cargo fetch")?;
    Ok(Setup {
        env,
        locked,
        members,
    })
}

fn one_crate(req: &Request, setup: &Setup, run: &dyn Runner, name: &str) -> Verdict {
    if !setup.members.iter().any(|m| m == name) {
        return Verdict::NotRun("not a member of this workspace".into());
    }
    let mut args = vec![
        req.step.as_str(),
        "-p",
        name,
        "--target",
        &req.target,
        "--message-format=short",
    ];
    args.extend(&setup.locked);
    let out = match run.run(&command("cargo", &args, Some(&req.root), &setup.env)) {
        Ok(o) => o,
        Err(e) => return Verdict::NotRun(format!("cargo could not start: {e}")),
    };
    println!(
        "::group::{name} (cargo exit {})\n{}{}::endgroup::",
        out.code, out.stdout, out.stderr
    );
    // 101 is cargo's "it did not compile"; anything else (a signal, a crash) says nothing about the crate
    match out.code {
        0 => Verdict::Green,
        101 => Verdict::Error(first_error(&out)),
        other => Verdict::NotRun(format!("cargo ended with {other}")),
    }
}

/// Checks crate by crate; `progress` sees the rows after every step (crates not reached yet are NOT RUN there).
pub fn check(
    req: &Request,
    run: &dyn Runner,
    clock: &dyn Clock,
    progress: &mut dyn FnMut(&[Row]),
) -> Vec<Row> {
    let start = clock.now();
    let all = |why: String| vec![(ALL.to_string(), Verdict::NotRun(why))];
    let setup = match prepare(req, run) {
        Ok(s) => s,
        Err(why) => return all(why),
    };
    let names = if req.packages.is_empty() {
        &setup.members
    } else {
        &req.packages
    };
    if names.is_empty() {
        return all("no crate to check".into());
    }
    let waiting = Verdict::NotRun("not reached".into());
    let mut rows: Vec<Row> = names.iter().map(|n| (n.clone(), waiting.clone())).collect();
    progress(&rows);
    for i in 0..rows.len() {
        rows[i].1 = if clock.now().saturating_sub(start) >= req.time_limit {
            Verdict::NotRun("not reached (time limit)".into())
        } else {
            one_crate(req, &setup, run, &rows[i].0)
        };
        progress(&rows);
    }
    rows
}

/// The table of one target, as Markdown for the job summary.
#[must_use]
pub fn table(target: &str, rows: &[Row]) -> String {
    step_table(target, "check", rows)
}

/// The table of one step (`check`, `clippy`, `test`) of one target; a target with several steps has one table per step.
#[must_use]
pub fn step_table(target: &str, step: &str, rows: &[Row]) -> String {
    let only = if step == "check" { " only" } else { "" };
    titled(&format!("{target} (cargo {step}{only}, information)"), rows)
}

/// The same table under another title.
fn titled(title: &str, rows: &[Row]) -> String {
    let mut t =
        format!("### platform-check {title}\n\n| crate | green / first error line |\n|---|---|\n");
    for (name, verdict) in rows {
        let text = match verdict {
            Verdict::Green => "green".to_string(),
            Verdict::Error(line) => line.chars().take(300).collect(),
            Verdict::NotRun(why) => format!("NOT RUN: {why}"),
        };
        let cell = |s: &str| s.replace('|', "\\|").replace(['\n', '\r', '\t'], " ");
        let _ = writeln!(t, "| {} | {} |", cell(name), cell(&text));
    }
    t
}

/// The table of a `--hold` run.
#[must_use]
pub fn hold_table(target: &str, rows: &[Row]) -> String {
    titled(
        &format!("{target} (--hold: every listed crate must be green)"),
        rows,
    )
}

/// `--hold`: rc 1 for every row that is not green (and for no row at all).
#[must_use]
pub fn hold_exit_code(rows: &[Row]) -> i32 {
    i32::from(rows.is_empty() || rows.iter().any(|r| r.1 != Verdict::Green))
}

/// rc 1 only when something could not run (or there is nothing at all); a compile error is rc 0.
#[must_use]
pub fn exit_code(rows: &[Row]) -> i32 {
    i32::from(rows.is_empty() || rows.iter().any(|r| matches!(r.1, Verdict::NotRun(_))))
}
