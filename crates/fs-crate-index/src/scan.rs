//! Pattern: Pipeline (pull path, ADR 0093): `scan` = job 1 (reads, packages, checks, writes a plan), `apply` = job 2 (only enters; the tool comes from its own job and is checked by sha256).
//!
//! The allow list lives in the registry repo itself (`allowed-sources.txt`): one line per source repo, `owner/repo <first-version> <package>...`;
//! the order of lines and packages does not matter for dependencies (`scan` orders them). A change of that file needs a review (CODEOWNERS, docs/crate-index.md).

mod order;
mod staging;
mod tag;
mod unit;

use std::path::PathBuf;

use anyhow::{ensure, Context, Result};

use crate::allow::{list_tags, parse_allow_file, url_of, Allow, Source};
use crate::plan::fold;
use staging::Staging;
use tag::{build, prepare};
use unit::{order_units, Unit};

/// The arguments of `scan`.
#[derive(clap::Args, Clone)]
pub struct ScanArgs {
    /// Allow list (`allowed-sources.txt` of the registry repo).
    #[arg(long)]
    pub allow: PathBuf,
    /// Checkout of the registry repo (read only here).
    #[arg(long)]
    pub registry_dir: PathBuf,
    /// Base URL of the source repos.
    #[arg(long, default_value = "https://github.com")]
    pub source_base: String,
    /// New, empty directory for the clones and the packaging output.
    #[arg(long)]
    pub work_dir: PathBuf,
    /// New, empty directory for the result: `plan.txt` and the `.crate` files (the hand-over to `apply`).
    #[arg(long)]
    pub out: PathBuf,
    /// `cargo-semver-checks` binary (pinned, checksum checked by the workflow). REQUIRED (r3, M2): without it a crate with a baseline cannot be checked, and then nothing is planned (RED).
    #[arg(long, required = true)]
    pub semver_checks: Option<PathBuf>,
    /// `fs-release` binary for the source gates (`check-sources --kind library --mode block --allow <allow list>`). REQUIRED for a source repo WITHOUT a tracked `Cargo.lock` (a library, decision 8e): `cargo package` then runs without `--locked`, so the supply-chain rule must be checked here; without the binary such a tag is RED, never unchecked.
    #[arg(long)]
    pub sources_gate: Option<PathBuf>,
    /// Name of the CI workflow of the source repos that must be green at the exact tag commit (`check`). REQUIRED: without it nothing is planned (RED), never "not checked = green".
    #[arg(long, required = true)]
    pub ci_gate: Option<String>,
    /// Program that reads the runs (`<cmd> api repos/<repo>/actions/runs?...`, `GH_TOKEN` in the environment).
    #[arg(long, default_value = "gh")]
    pub ci_cmd: String,
    /// File the notice of a `semver-skip` line is appended to (`$GITHUB_STEP_SUMMARY` of the job); unset = the job log only.
    #[arg(long, env = "GITHUB_STEP_SUMMARY")]
    pub step_summary: Option<PathBuf>,
    /// The `data/` folder of the tool checkout (`rename-stage2-map.toml`, `retired-crate-names.tsv`): what a `semver-skip-package` line is judged by. Unset = such a line is RED.
    #[arg(long)]
    pub tool_data: Option<PathBuf>,
    /// Time budget of the whole scan in minutes: after it no NEW unit (tag) is started; what is left stays for the next run (the index workflow runs every 15 minutes), said as a `BUDGET:` note.
    /// A scan never works without a limit (a run of the 0.8.1 + 0.8.2 tags of fs-kernel-interfaces ran past 40 minutes and looked hung). 0 = no limit (tests only).
    #[arg(long, default_value_t = 25)]
    pub budget_minutes: u64,
    /// How long a tag may stay deferred (its dependency not in the index): counted from the commit date of the tag. After it the scan is RED and names the dependency
    /// (a deferral is a wait, never a place to rot). 0 = no limit (tests only).
    #[arg(long, default_value_t = 24)]
    pub defer_hours: u64,
}

/// Result of a scan: how many crates are in the plan and the first problem (the scan stops there; earlier tags stay in the plan).
#[derive(Debug)]
pub struct ScanReport {
    pub entries: usize,
    pub notes: Vec<String>,
    pub error: Option<String>,
}

/// Job 1: finds new tags of the allowed repos, checks them, packages them, writes `plan.txt` and the `.crate` files. Nothing is written to the registry.
///
/// # Errors
/// Only for unusable arguments; a problem with a tag is reported in `ScanReport::error` (and the scan stops there).
pub fn scan(a: &ScanArgs) -> Result<ScanReport> {
    let allow = parse_allow_file(&std::fs::read_to_string(&a.allow).context("allow list")?)?;
    for d in [&a.work_dir, &a.out] {
        ensure!(
            !d.exists() || d.read_dir()?.next().is_none(),
            "{} must be new or empty",
            d.display()
        );
        std::fs::create_dir_all(d)?;
    }
    let mut report = ScanReport {
        entries: 0,
        notes: Vec::new(),
        error: None,
    };
    let started = std::time::Instant::now();
    let (units, stopped) = collect(a, &allow.sources, &mut report);
    let mut plan = String::new();
    report.error = stopped;
    if let Err(e) = build_all(a, units, &allow, &mut plan, &mut report, started) {
        report.error = Some(match report.error.take() {
            Some(first) => format!("{first}\n{e:#}"),
            None => format!("{e:#}"),
        });
    }
    std::fs::write(a.out.join("plan.txt"), plan)?;
    // `reg-index` leaves a lock file when it reads: the registry checkout stays as it was
    let _ = std::fs::remove_file(a.registry_dir.join(".cargo-index-lock"));
    Ok(report)
}

/// The checked checkouts of the run (allow-list order, tags oldest first) and the first problem, at which the collecting stops.
fn collect(
    a: &ScanArgs,
    sources: &[Source],
    report: &mut ScanReport,
) -> (Vec<Unit>, Option<String>) {
    let mut units = Vec::new();
    for s in &fold(sources) {
        let tags = match list_tags(&url_of(&a.source_base, &s.repo)) {
            Ok(t) => t,
            Err(e) => return (units, Some(format!("{e:#}"))),
        };
        // a line without any tag from its start version on was not checked: said, not "0 planned" in green
        for from in &s.froms {
            if !tags.iter().any(|t| &t.version >= from) {
                report
                    .notes
                    .push(format!("NOT CHECKED: {} {from}: kein Tag", s.repo));
            }
        }
        let first = s.first();
        for t in tags
            .iter()
            .filter(|t| first.is_some_and(|f| &t.version >= f))
        {
            match prepare(a, s, t, report) {
                Ok(u) => units.extend(u),
                Err(e) => return (units, Some(format!("{} {}: {e:#}", s.repo, t.name))),
            }
        }
    }
    (units, None)
}

/// Packages the units in dependency order; stops at the first red one (the plan keeps what is before it).
fn build_all(
    a: &ScanArgs,
    units: Vec<Unit>,
    allow: &Allow,
    plan: &mut String,
    report: &mut ScanReport,
    started: std::time::Instant,
) -> Result<()> {
    let mut staging = Staging::default();
    // progress floor: a run always plans at least one unit/package before the budget counts, so a slow collect can never make every run plan nothing
    let mut planned = 0_usize;
    let over = |planned: usize| planned > 0 && budget_spent(a.budget_minutes, started.elapsed());
    let ordered = order_units(units)?;
    // a bad group is quarantined: said (note and, after the rest was planned, the run's error), never allowed to stop the unrelated groups
    for h in &ordered.held {
        report.notes.push(format!("QUARANTINED: {h}"));
    }
    let quarantined = ordered.held.first().cloned();
    let total = ordered.units.len();
    // what the units planned so far bring: a later unit may rely on it. A deferred unit brings nothing, so a unit that needs it is deferred too.
    let mut offered: Vec<(String, semver::Version)> = Vec::new();
    let mut stale: Vec<String> = Vec::new();
    'units: for (done, u) in ordered.units.into_iter().enumerate() {
        if over(planned) {
            // what is planned so far is a complete prefix in dependency order: it is entered, the rest comes with the next run
            report.notes.push(format!(
                "BUDGET: stopped after {} min with {done} of {total} unit(s) planned; {} unit(s) are left for the next run (nothing is lost, the index workflow runs again)",
                a.budget_minutes,
                total - done
            ));
            break;
        }
        let what = format!("{} {}", u.repo, u.tag.name);
        // a unit whose own dependency minimum nobody offers is DEFERRED (said, skipped, never red): it is entered by a later run when the
        // dependency is in the index; one such tag must not stop the tags that do not need it
        if let Some(missing) = u
            .unmet(&a.registry_dir, &offered)
            .with_context(|| what.clone())?
        {
            let line = format!(
                "DEFERRED: {what}: {missing}, not indexed yet and not in this run; it is entered by a later run"
            );
            summary_warning(a.step_summary.as_deref(), &line)?;
            report.notes.push(line);
            let age = age_hours(&u);
            if a.defer_hours > 0 && age.is_some_and(|h| h > a.defer_hours) {
                stale.push(format!(
                    "{what} is deferred for {} h (limit {} h): {missing}; release the dependency or take the tag off the allow list",
                    age.unwrap_or_default(),
                    a.defer_hours
                ));
            }
            continue;
        }
        let brings: Vec<_> = u.brings().collect();
        if u.from_run.is_empty() {
            build(a, &u, allow, plan, report).with_context(|| what)?;
            planned += 1;
            offered.extend(brings);
            continue;
        }
        // staged registry: one package at a time, each offered after the one before it was planned
        let steps = if u.pending.len() > 1 {
            u.parts()
        } else {
            vec![u]
        };
        for part in steps {
            if over(planned) {
                // inside a unit too: the parts before are planned in dependency order, the entered ones are no longer pending at the next run, which goes on with the rest;
                // the tag is PARTIAL until then (siblings of one tag missing). Break, never return: the quarantine verdict below must still be given.
                report.notes.push(format!(
                    "BUDGET: stopped after {} min inside {what}; PARTIAL: the packages of {what} not planned yet are left for the next run (nothing is lost, the index workflow runs again)",
                    a.budget_minutes
                ));
                break 'units;
            }
            let _staged = staging
                .offer(a, plan, &part.from_run)
                .with_context(|| what.clone())?;
            build(a, &part, allow, plan, report).with_context(|| what.clone())?;
            planned += 1;
        }
        offered.extend(brings);
    }
    // a deferral that is too old is red, so a dependency that never comes is seen
    ensure!(stale.is_empty(), "DEFERRED TOO LONG: {}", stale.join("; "));
    // the rest is planned; the run stays red so the bad group is not forgotten (the plan above is kept and can be entered)
    quarantine_verdict(quarantined, report)
}

/// The end of a scan that planned what it could: red naming the quarantined group, whatever else ended the loops (a budget stop included).
fn quarantine_verdict(quarantined: Option<String>, report: &ScanReport) -> Result<()> {
    match quarantined {
        Some(first) => Err(anyhow::anyhow!(
            "{} group(s) quarantined, the others are planned; first: {first}",
            report
                .notes
                .iter()
                .filter(|n| n.starts_with("QUARANTINED:"))
                .count()
        )),
        None => Ok(()),
    }
}

/// Is the time budget (minutes, 0 = no limit) used up? The budget is checked between units and between the packages of a staged unit; a unit that is ONE `cargo package`
/// call (no staged registry) is not interrupted, so one very big tag can still overrun it.
fn budget_spent(minutes: u64, elapsed: std::time::Duration) -> bool {
    minutes > 0 && elapsed >= std::time::Duration::from_secs(minutes * 60)
}

#[cfg(test)]
mod budget_tests {
    use super::{budget_spent, quarantine_verdict, ScanReport};
    use std::time::Duration;

    #[test]
    fn a_quarantined_group_is_red_even_when_the_budget_ended_the_run() {
        let rep = ScanReport {
            entries: 1,
            notes: vec![
                "QUARANTINED: x v1".into(),
                "BUDGET: stopped after 25 min inside y v2; PARTIAL: ...".into(),
            ],
            error: None,
        };
        let e = quarantine_verdict(Some("x v1".into()), &rep)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("1 group(s) quarantined") && e.contains("x v1"),
            "{e}"
        );
        assert!(quarantine_verdict(None, &rep).is_ok());
    }

    #[test]
    fn the_budget_is_a_limit_and_zero_means_none() {
        assert!(!budget_spent(25, Duration::from_secs(1499)));
        assert!(budget_spent(25, Duration::from_mins(25)));
        assert!(!budget_spent(0, Duration::from_secs(10_000_000)));
    }
}

/// Hours since the commit of the tag (`git log -1 --format=%ct`); none when the date cannot be read (the limit then does not fire: said by the note, not guessed).
fn age_hours(u: &Unit) -> Option<u64> {
    let out = std::process::Command::new("git")
        .args(["log", "-1", "--format=%ct", &u.commit])
        .current_dir(&u.dir)
        .output()
        .ok()?;
    let then: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(now.saturating_sub(then) / 3600)
}

/// A deferral as a warning in the job summary (never only in the log of a green run).
fn summary_warning(summary: Option<&std::path::Path>, line: &str) -> Result<()> {
    use std::io::Write as _;
    let Some(path) = summary else { return Ok(()) };
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("cannot append to {}", path.display()))?;
    writeln!(f, "WARNING: {line}")?;
    Ok(())
}
