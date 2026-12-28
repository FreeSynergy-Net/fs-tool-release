//! `fs-release-chain queue <repo>...`: the jam of the CI runner pool, read BEFORE a push.
//!
//! Pattern: Facade (one read only command: `gh run list` per repo, a pure summary per repo, one result line; nothing is changed on GitHub).
//!
//! It prints, per repo and per branch, the queued and the running runs, the count and the age of the oldest queued run, the runs of the caller's own
//! branches (`--mine <prefix>`), and the runs that a newer run of the same branch and workflow has superseded (the ones to cancel). Exit 1 when a repo
//! has more queued runs than `--limit`, so a session sees the jam before it adds to it.

use std::collections::BTreeMap;

use clap::Args;
use serde::Deserialize;

use crate::origin::now_secs;
use fs_tool_sys::sys::{Cmd, Runner, SystemRunner};

/// The organization a bare repo name belongs to.
const ORG: &str = "FreeSynergy-Net";
/// How many recent runs of a repo are read (the newest ones; older runs are not waiting).
const READ_LIMIT: &str = "100";

/// The arguments of `queue`.
#[derive(Args)]
pub struct QueueArgs {
    /// The repos (name or `owner/name`) to look at.
    #[arg(required = true)]
    pub repos: Vec<String>,
    /// More queued runs than this in one repo is red (exit 1).
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    /// A branch prefix that is the caller's own (repeatable): its waiting runs are named one by one.
    #[arg(long = "mine")]
    pub mine: Vec<String>,
}

/// One run of `gh run list --json databaseId,status,headBranch,name,createdAt`.
#[derive(Debug, Clone, Deserialize)]
pub struct Row {
    /// The run id.
    #[serde(rename = "databaseId")]
    pub id: u64,
    /// `queued`, `in_progress`, `completed`, `waiting`, `pending`, `requested`.
    pub status: String,
    /// The branch the run is for.
    #[serde(rename = "headBranch")]
    pub branch: String,
    /// The workflow name.
    pub name: String,
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    #[serde(rename = "createdAt")]
    pub created_at: String,
}

/// What one repo shows.
#[derive(Debug, Default)]
pub struct Summary {
    /// Runs that wait for a runner.
    pub queued: usize,
    /// Runs that run now.
    pub running: usize,
    /// The age of the oldest queued run in seconds.
    pub oldest_queued_secs: Option<u64>,
    /// The lines to print under the repo line.
    pub lines: Vec<String>,
}

/// Seconds since 1970 of `YYYY-MM-DDTHH:MM:SSZ` (None for any other shape).
#[must_use]
pub fn epoch_of(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return None;
    }
    let num = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    // days from civil (proleptic Gregorian), counted from 1970-01-01
    let y = if month <= 2 { year - 1 } else { year };
    let era = y / 400;
    let year_of_era = y - era * 400;
    let month_index = (month + 9) % 12;
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = (era * 146_097 + day_of_era).checked_sub(719_468)?;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// `5s`, `12m`, `3h`: the age in the biggest whole unit.
#[must_use]
pub fn age_text(secs: u64) -> String {
    match secs {
        0..=119 => format!("{secs}s"),
        120..=7199 => format!("{}m", secs / 60),
        _ => format!("{}h", secs / 3600),
    }
}

fn waiting(status: &str) -> bool {
    matches!(status, "queued" | "waiting" | "pending" | "requested")
}

/// The summary of one repo from its recent runs; `now` is the clock, `mine` the prefixes of the caller's own branches.
#[must_use]
pub fn summarize(rows: &[Row], now: u64, mine: &[String]) -> Summary {
    let open: Vec<&Row> = rows
        .iter()
        .filter(|r| waiting(&r.status) || r.status == "in_progress")
        .collect();
    let age = |r: &Row| epoch_of(&r.created_at).map(|t| now.saturating_sub(t));
    let mut out = Summary::default();
    let mut per_branch: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for r in &open {
        let entry = per_branch.entry(r.branch.as_str()).or_default();
        if waiting(&r.status) {
            out.queued += 1;
            entry.0 += 1;
            out.oldest_queued_secs = out.oldest_queued_secs.max(age(r));
        } else {
            out.running += 1;
            entry.1 += 1;
        }
    }
    for (branch, (queued, running)) in &per_branch {
        out.lines
            .push(format!("  {branch}: {queued} queued, {running} running"));
    }
    for r in open
        .iter()
        .filter(|r| mine.iter().any(|p| r.branch.starts_with(p.as_str())))
    {
        let how_old = age(r).map_or("?".into(), age_text);
        out.lines.push(format!(
            "  mine: {} {} {} {} {how_old}",
            r.id, r.branch, r.name, r.status
        ));
    }
    // a newer open run of the same branch and workflow supersedes the older ones: those are the runs to cancel
    let mut newest: BTreeMap<(&str, &str), u64> = BTreeMap::new();
    for r in &open {
        let key = (r.branch.as_str(), r.name.as_str());
        let t = epoch_of(&r.created_at).unwrap_or(0);
        let slot = newest.entry(key).or_insert(t);
        *slot = (*slot).max(t);
    }
    for r in &open {
        let t = epoch_of(&r.created_at).unwrap_or(0);
        if t < newest[&(r.branch.as_str(), r.name.as_str())] {
            out.lines.push(format!(
                "  superseded, cancel: {} {} {}",
                r.id, r.branch, r.name
            ));
        }
    }
    out
}

fn slug_of(repo: &str) -> String {
    if repo.contains('/') {
        repo.to_owned()
    } else {
        format!("{ORG}/{repo}")
    }
}

fn recent_runs(runner: &dyn Runner, slug: &str) -> Result<Vec<Row>, String> {
    let cmd = Cmd {
        program: "gh".into(),
        args: [
            "run",
            "list",
            "-R",
            slug,
            "--limit",
            READ_LIMIT,
            "--json",
            "databaseId,status,headBranch,name,createdAt",
        ]
        .iter()
        .map(|a| (*a).into())
        .collect(),
        ..Cmd::default()
    };
    let out = runner
        .run(&cmd)
        .map_err(|e| format!("gh run list {slug}: {e}"))?;
    if !out.ok() {
        return Err(format!("gh run list {slug}: {}", out.first_error()));
    }
    serde_json::from_str(&out.stdout)
        .map_err(|e| format!("gh run list {slug}: not the expected JSON: {e}"))
}

/// The whole command with a given runner and clock: the printed text and the exit code (0 within the limit, 1 above it or unreadable).
#[must_use]
pub fn report(runner: &dyn Runner, now: u64, args: &QueueArgs) -> (String, i32) {
    let mut text = String::new();
    let mut red: Vec<String> = Vec::new();
    for repo in &args.repos {
        let slug = slug_of(repo);
        if let Err(why) = fs_tool_sys::slug::validate(&slug) {
            red.push(format!("{repo}: {why}"));
            continue;
        }
        match recent_runs(runner, &slug) {
            Ok(rows) => {
                let s = summarize(&rows, now, &args.mine);
                let oldest = s.oldest_queued_secs.map_or("none".into(), age_text);
                text.push_str(&format!(
                    "{slug}: {} queued, {} running, oldest queued {oldest}\n",
                    s.queued, s.running
                ));
                for line in &s.lines {
                    text.push_str(line);
                    text.push('\n');
                }
                if s.queued > args.limit {
                    red.push(format!("{slug}: {} queued, limit {}", s.queued, args.limit));
                }
            }
            Err(why) => red.push(why),
        }
    }
    if red.is_empty() {
        text.push_str(&format!(
            "DONE queue: every repo is within {} queued runs\n",
            args.limit
        ));
        (text, 0)
    } else {
        text.push_str(&format!("RED queue: {}\n", red.join("; ")));
        (text, 1)
    }
}

/// `queue`: prints the report and returns the exit code.
#[must_use]
pub fn run(args: &QueueArgs) -> i32 {
    let (text, code) = report(
        &SystemRunner::default(),
        u64::try_from(now_secs()).unwrap_or(0),
        args,
    );
    print!("{text}");
    code
}
