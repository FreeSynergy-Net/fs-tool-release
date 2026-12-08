//! Pattern: Adapter (every check of `fs-gate` runs as a [`Task`] of the one run loop; plus the command line `fs-release gate`).

use std::fs;
use std::path::PathBuf;

use clap::Args;
use fs_gate::audit::{Audit, Judged};
use fs_gate::check::Check;
use fs_gate::contracts::{self, Contracts};
use fs_gate::names::{ProfileName, RepoId, RepoName};
use fs_gate::profile::{self, Profiles};
use fs_gate::ratchet::Ratchet;
use fs_gate::registry;
use fs_gate::stock::{self, Stock};
use fs_gate::subject::Repo;
use fs_release_chain::outcome::Stop;

use crate::program_code::git_show;
use crate::task::{run_all, Task, SKIPPED};

const LIST_PATH: &str = "data/gate-stock.toml";

impl<K: Check> Task<Audit<'_>> for K {
    fn name(&self) -> &'static str {
        self.id().text()
    }

    /// Checks are independent: one report shows all reds.
    fn continue_on_red(&self) -> bool {
        true
    }

    fn run(&self, audit: &Audit<'_>) -> Result<String, Stop> {
        match audit.run(self) {
            Judged::Clean => Ok("clean".into()),
            Judged::Noted(n) => Ok(format!("{n} new findings noted")),
            Judged::NotTaken(n) => Ok(format!("{n} findings, stock not taken")),
            Judged::Skipped(why) => Ok(format!("{SKIPPED}{}", why.0)),
            Judged::Red(line) => Err(Stop::Red { line }),
        }
    }
}

/// `fs-release gate <dir> --repo-id N --repo NAME [--profile report] [--out FILE] [--stock-out FILE]`
/// or `fs-release gate <fs-release checkout> --list-ratchet [--baseline FILE]`.
#[derive(Args, Debug, Clone)]
pub struct GateArgs {
    /// The checkout to look at (with `--list-ratchet`: a checkout of fs-release).
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// GitHub `repository_id`; without it no stock applies.
    #[arg(long, default_value_t = 0)]
    repo_id: u64,
    /// `OWNER/NAME`, for the report.
    #[arg(long, default_value = "unnamed")]
    repo: String,
    /// A profile of `data/gate-profiles.toml`.
    #[arg(long, default_value = "report")]
    profile: String,
    /// Writes the to-do list here.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Writes the stock this run would take here.
    #[arg(long)]
    stock_out: Option<PathBuf>,
    /// Only compares the stock list with the one of `origin/main`.
    #[arg(long)]
    list_ratchet: bool,
    /// The base list instead of `origin/main`.
    #[arg(long)]
    baseline: Option<PathBuf>,
}

/// Exit code: 0 not red, 1 red, 2 bad input or the gate could not look.
#[must_use]
pub fn run(args: &GateArgs) -> i32 {
    go(args).unwrap_or_else(|e| {
        eprintln!("error: [gate] {e}");
        2
    })
}

fn read(path: &PathBuf) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn go(a: &GateArgs) -> Result<i32, String> {
    let contracts = Contracts::parse(contracts::EMBEDDED).map_err(|e| e.0)?;
    let checks = registry::all(&contracts);
    let ids = registry::ids(&checks);
    if a.list_ratchet {
        let new = Stock::parse(&read(&a.dir.join(LIST_PATH))?, &ids).map_err(|e| e.0)?;
        let base = match &a.baseline {
            Some(p) => Some(read(p)?),
            None => git_show(&a.dir, LIST_PATH)?,
        };
        let base = Stock::parse(base.as_deref().unwrap_or(""), &ids).map_err(|e| e.0)?;
        for note in new.notes_since(&base) {
            println!("note: [gate-ratchet] {note}");
        }
        let rows = new.loosened_since(&base);
        for r in &rows {
            println!("red: [gate-ratchet] {}", r.0);
        }
        println!("gate: ratchet {} finding(s)", rows.len());
        return Ok(i32::from(!rows.is_empty()));
    }
    let profiles = Profiles::parse(profile::EMBEDDED, &ids).map_err(|e| e.0)?;
    let profile = profiles
        .named(&ProfileName(a.profile.clone()))
        .map_err(|e| e.0)?;
    let stock = Stock::parse(stock::EMBEDDED, &ids).map_err(|e| e.0)?;
    let repo = Repo::read(&a.dir, RepoId(a.repo_id), RepoName(a.repo.clone()))
        .map_err(|e| format!("could not look: {}", e.0))?;
    let tasks: Vec<Box<dyn Task<Audit<'_>>>> = profile
        .select(checks)
        .into_iter()
        .map(|c| Box::new(c) as Box<dyn Task<Audit<'_>>>)
        .collect();
    let audit = Audit::new(&repo, profile, &stock);
    let (records, stop) = run_all(&tasks, &audit);
    let report = audit.into_report();
    for r in &records {
        let detail = r.first_error.as_deref().unwrap_or(&r.detail);
        println!("{}: [gate {}] {detail}", r.status, r.name);
    }
    let write = |path: &PathBuf, text: String| {
        fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    if let Some(path) = &a.out {
        write(path, report.to_string())?;
    }
    if let Some(path) = &a.stock_out {
        let taken = Stock::of(report.stock_entries(&repo));
        write(path, taken.text().map_err(|e| e.0)?)?;
    }
    Ok(i32::from(stop.is_some()))
}
