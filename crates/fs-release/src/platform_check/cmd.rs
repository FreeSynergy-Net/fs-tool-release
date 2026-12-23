//! Pattern: Facade (the command line of `platform-check` in, [`check`] behind it; rc 0 ran, rc 1 something could NOT RUN (with `--hold` or `--list-ratchet`: a finding), rc 2 bad input or the report cannot be written).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::Args;
use fs_release_chain::sys::{SystemClock, SystemRunner};

use super::hold::{HoldList, EMBEDDED, LIST_PATH};
use super::{
    check, exit_code, hold_exit_code, hold_table, step_table, targets, Request, Row, LINUX_ONLY,
    PLATFORMS,
};
use crate::program_code::git_show;
use fs_gate::ratchet::Ratchet;

/// How a run is shown and what it returns: information (one table per step), or the gate of `--hold`.
type Render = fn(&str, &str, &[Row]) -> String;
type Rc = fn(&[Row]) -> i32;

fn information(target: &str, step: &str, rows: &[Row]) -> String {
    step_table(target, step, rows)
}

fn gate(target: &str, _: &str, rows: &[Row]) -> String {
    hold_table(target, rows)
}

/// `cargo check` per crate for one mobile target, one table; information only (rc 1 = something could NOT RUN). `--hold` makes the listed crates a gate.
#[derive(Args, Clone)]
pub struct PlatformArgs {
    /// Print the matrix of the workflow (JSON, from `data/platform-targets.toml` of this revision) and stop.
    #[arg(long, conflicts_with_all = ["hold", "list_ratchet"])]
    print_matrix: bool,
    /// The checkout to check.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// The Rust target, e.g. aarch64-linux-android (with `--hold` the list says it).
    #[arg(long, required_unless_present_any = ["hold", "list_ratchet", "print_matrix"])]
    target: Option<String>,
    /// The gate: check the crates `data/ios-green.toml` lists for `--repo`; every one must compile (no SDK, pure Rust).
    #[arg(long, requires = "repo", conflicts_with_all = ["target", "packages"])]
    hold: bool,
    /// `OWNER/NAME` of the checked repo (context `github.repository`).
    #[arg(long)]
    repo: Option<String>,
    /// GitHub `repository_id` of the checked repo (stays when it is renamed).
    #[arg(long, default_value_t = 0)]
    repo_id: u64,
    /// The list file (default: the list embedded in this fs-release revision, never one of the caller).
    #[arg(long)]
    list: Option<PathBuf>,
    /// Compare the list of `dir` (a checkout of fs-release) with `origin/main`: a crate leaves only with a reason line.
    #[arg(long, conflicts_with = "hold")]
    list_ratchet: bool,
    /// The list to compare with, instead of the one on `origin/main`.
    #[arg(long, hide = true)]
    baseline: Option<PathBuf>,
    /// Space separated crate names; empty = every member of the workspace.
    #[arg(long, default_value = "", allow_hyphen_values = true)]
    packages: String,
    /// No further crate is started after this many minutes.
    #[arg(long, default_value_t = 60)]
    time_limit_minutes: u64,
    /// Also write the table to this file (rewritten after every crate).
    #[arg(long)]
    report: Option<PathBuf>,
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &PlatformArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("fs-release platform-check: {e}");
            2
        }
    }
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn go(a: &PlatformArgs) -> Result<i32, String> {
    if a.list_ratchet {
        return ratchet_run(a);
    }
    if a.print_matrix {
        println!(
            "{}",
            targets::TargetList::parse(targets::EMBEDDED)?.matrix_json()
        );
        return Ok(0);
    }
    let mut req = Request {
        root: a.dir.clone(),
        target: a.target.clone().unwrap_or_default(),
        step: "check".into(),
        platforms: PLATFORMS,
        packages: a.packages.split_whitespace().map(String::from).collect(),
        ndk: std::env::var_os("ANDROID_NDK_LATEST_HOME").map(PathBuf::from),
        time_limit: Duration::from_secs(a.time_limit_minutes.saturating_mul(60)),
    };
    let (mut render, mut rc): (Render, Rc) = (information, exit_code);
    let mut steps = targets::TargetList::parse(targets::EMBEDDED)?.steps_of(&req.target);
    if a.hold {
        let list = HoldList::parse(&match &a.list {
            Some(p) => read(p)?,
            None => EMBEDDED.to_string(),
        })?;
        let repo = a.repo.as_deref().unwrap_or_default();
        req.packages = list.crates_of(a.repo_id, repo);
        if req.packages.is_empty() {
            let line = format!(
                "platform-check: {repo}: no crate listed for {}, nothing to hold",
                list.target
            );
            println!("{line}");
            if let Some(p) = &a.report {
                fs::write(p, format!("{line}\n")).map_err(|e| format!("{}: {e}", p.display()))?;
            }
            return Ok(0);
        }
        (req.target, req.platforms) = (list.target, LINUX_ONLY);
        (render, rc) = (gate, hold_exit_code);
        steps = vec!["check".into()];
    }
    // one table per step; the report file always holds the finished tables and the running one
    let mut done = String::new();
    let mut worst = 0;
    for step in steps {
        req.step.clone_from(&step);
        let write = |text: &str| {
            let Some(path) = &a.report else { return true };
            fs::File::create(path)
                .and_then(|mut f| f.write_all(format!("{done}{text}").as_bytes()))
                .map_err(|e| eprintln!("fs-release platform-check: {}: {e}", path.display()))
                .is_ok()
        };
        let rows = check(
            &req,
            &SystemRunner::default(),
            &SystemClock::new(),
            &mut |r| {
                write(&render(&req.target, &step, r));
            },
        );
        let text = render(&req.target, &step, &rows);
        print!("{text}");
        if !write(&text) {
            return Ok(2);
        }
        done.push_str(&text);
        done.push('\n');
        worst = worst.max(rc(&rows));
    }
    Ok(worst)
}

fn ratchet_run(a: &PlatformArgs) -> Result<i32, String> {
    let new = match &a.list {
        Some(p) => read(p)?,
        None => read(&a.dir.join(LIST_PATH))?,
    };
    let new = HoldList::parse(&new)?;
    let base = match &a.baseline {
        Some(p) => Some(read(p)?),
        None => git_show(&a.dir, LIST_PATH)?,
    };
    let Some(base) = base else {
        println!("platform-check: ratchet: no {LIST_PATH} on origin/main yet, first list");
        return Ok(0);
    };
    let base = HoldList::parse(&base).map_err(|e| format!("baseline: {e}"))?;
    let rows = new.loosened_since(&base);
    for r in &rows {
        println!("red: [ios-ratchet] {}", r.0);
    }
    println!("platform-check: ratchet {} finding(s)", rows.len());
    Ok(i32::from(!rows.is_empty()))
}
