//! Pattern: Pipeline (pull path, ADR 0093): `scan` = job 1 (reads, packages, checks, writes a plan), `apply` = job 2 (only enters; the tool comes from its own job and is checked by sha256).
//!
//! The allow list lives in the registry repo itself (`allowed-sources.txt`): one line per source repo, `owner/repo <first-version> <package>...`, the
//! packages in dependency order (a package may depend on the ones before it). A change of that file needs a review (CODEOWNERS, docs/crate-index.md).

mod tag;

use std::path::PathBuf;

use anyhow::{ensure, Context, Result};

use crate::allow::{list_tags, parse_allow, url_of};
use crate::plan::fold;
use tag::scan_tag;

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
    let sources = parse_allow(&std::fs::read_to_string(&a.allow).context("allow list")?)?;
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
    let mut plan = String::new();
    'all: for s in &fold(&sources) {
        let tags = match list_tags(&url_of(&a.source_base, &s.repo)) {
            Ok(t) => t,
            Err(e) => {
                report.error = Some(format!("{e:#}"));
                break;
            }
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
            match scan_tag(a, s, t, &mut plan, &mut report) {
                Ok(()) => {}
                Err(e) => {
                    report.error = Some(format!("{} {}: {e:#}", s.repo, t.name));
                    break 'all;
                }
            }
        }
    }
    std::fs::write(a.out.join("plan.txt"), plan)?;
    // `reg-index` leaves a lock file when it reads: the registry checkout stays as it was
    let _ = std::fs::remove_file(a.registry_dir.join(".cargo-index-lock"));
    Ok(report)
}
