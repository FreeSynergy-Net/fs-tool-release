//! Pattern: Facade (`platform-check` over a LIST of repos in one run: clone each, check each crate, one table per target and step).
//!
//! `fs-release platform-all --runner R` (workflow `platform-all.yml`, by hand): the repos are DATA (`data/platform-repos.toml`), the targets are
//! `data/platform-targets.toml` filtered by the runner. A crate that does not compile for a target is a row, never a red run; a row the data names
//! as `not-for` (a closed reason code and one line) is shown as expected. Red (rc 1) means only that something could NOT RUN.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use clap::Args;
use fs_release_chain::sys::{Clock, Cmd, Runner, SystemClock, SystemRunner};
use serde::Deserialize;

use crate::platform_check::targets::{TargetList, EMBEDDED as TARGETS};
use crate::platform_check::{check, Request, Row, Verdict, PLATFORMS};

/// The list shipped with this revision of fs-release.
pub const EMBEDDED: &str = include_str!("../../../data/platform-repos.toml");
/// The closed set of reason codes of a `not-for` row (what makes a crate unfit for a target by design).
const CODES: &[&str] = &[
    "sockets",
    "native-only",
    "desktop-shell",
    "native-tool",
    "foreign",
];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RepoRow {
    name: String,
}

/// A crate that is not meant for a target: shown as expected, with its reason (`<code>: <one line>`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotFor {
    pub repo: String,
    #[serde(rename = "crate")]
    pub krate: String,
    pub target: String,
    pub reason: String,
}

/// The whole file: the repos to check and what is expected not to build.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepoList {
    repo: Vec<RepoRow>,
    #[serde(rename = "not-for", default)]
    not_for: Vec<NotFor>,
}

impl RepoList {
    /// Parses and checks a list text.
    ///
    /// # Errors
    /// Not valid TOML, a repo or a `not-for` row twice, a `not-for` repo that is not listed, or a reason that is not `<code>: <text>` with a known code.
    pub fn parse(text: &str) -> Result<Self, String> {
        let list: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for (i, r) in list.repo.iter().enumerate() {
            if list.repo[..i].iter().any(|o| o.name == r.name) {
                return Err(format!("{}: listed twice", r.name));
            }
        }
        for (i, n) in list.not_for.iter().enumerate() {
            let at = format!("not-for {} {} {}", n.repo, n.krate, n.target);
            if !list.repo.iter().any(|r| r.name == n.repo) {
                return Err(format!("{at}: the repo is not in the list"));
            }
            if list.not_for[..i]
                .iter()
                .any(|o| (&o.repo, &o.krate, &o.target) == (&n.repo, &n.krate, &n.target))
            {
                return Err(format!("{at}: listed twice"));
            }
            let fits = matches!(
                n.reason.split_once(": "),
                Some((code, line)) if CODES.contains(&code) && !line.trim().is_empty()
            );
            if !fits {
                return Err(format!(
                    "{at}: the reason must be `<code>: <one line>` with a code of {CODES:?}"
                ));
            }
        }
        Ok(list)
    }

    /// The names of the listed repos, in file order.
    #[must_use]
    pub fn repos(&self) -> Vec<&str> {
        self.repo.iter().map(|r| r.name.as_str()).collect()
    }

    /// The reason a crate is not meant for a target, when the data says so.
    #[must_use]
    pub fn expected(&self, repo: &str, krate: &str, target: &str) -> Option<&str> {
        self.not_for
            .iter()
            .find(|n| n.repo == repo && n.krate == krate && n.target == target)
            .map(|n| n.reason.as_str())
    }
}

/// One table of one target and step over all repos: expected rows say so and are not errors.
#[must_use]
pub fn table(list: &RepoList, target: &str, step: &str, rows: &[(String, Row)]) -> String {
    let mut t = format!(
        "### platform-all {target} (cargo {step}, information)\n\n| repo | crate | green / expected / first error line |\n|---|---|---|\n"
    );
    for (repo, (krate, verdict)) in rows {
        let text = match verdict {
            Verdict::Green => "green".to_string(),
            Verdict::Error(line) => match list.expected(repo, krate, target) {
                Some(why) => format!("expected: {why}"),
                None => line.chars().take(300).collect(),
            },
            Verdict::NotRun(why) => format!("NOT RUN: {why}"),
        };
        let cell = |s: &str| s.replace('|', "\\|").replace(['\n', '\r', '\t'], " ");
        let _ = writeln!(t, "| {} | {} | {} |", cell(repo), cell(krate), cell(&text));
    }
    t
}

/// rc 1 only when something could not run (or there is nothing at all); a compile error, expected or not, is rc 0.
#[must_use]
pub fn exit_code(rows: &[(String, Row)]) -> i32 {
    i32::from(rows.is_empty() || rows.iter().any(|r| matches!(r.1 .1, Verdict::NotRun(_))))
}

fn clone(run: &dyn Runner, repo: &str, dir: &Path) -> Result<(), String> {
    let url = format!("https://github.com/{repo}.git");
    let c = Cmd {
        program: "git".into(),
        args: [
            "clone",
            "--quiet",
            "--depth",
            "1",
            url.as_str(),
            &dir.display().to_string(),
        ]
        .map(String::from)
        .to_vec(),
        ..Cmd::default()
    };
    match run.run(&c) {
        Ok(o) if o.ok() => Ok(()),
        Ok(o) => Err(format!("clone failed: {}", o.first_error())),
        Err(e) => Err(format!("git could not start: {e}")),
    }
}

/// Every listed repo for one target and step: clone, check each crate. A repo that cannot be cloned is one `NOT RUN` row.
pub fn all_repos(
    list: &RepoList,
    run: &dyn Runner,
    clock: &dyn Clock,
    work: &Path,
    target: &str,
    step: &str,
    limit: Duration,
) -> Vec<(String, Row)> {
    let mut rows = Vec::new();
    for repo in list.repos() {
        let dir = work.join(repo.replace('/', "__"));
        let found = if dir.is_dir() {
            Ok(())
        } else {
            clone(run, repo, &dir)
        };
        match found {
            Err(why) => rows.push((
                repo.to_string(),
                ("(all crates)".to_string(), Verdict::NotRun(why)),
            )),
            Ok(()) => {
                let req = Request {
                    root: dir,
                    target: target.to_string(),
                    step: step.to_string(),
                    platforms: PLATFORMS,
                    packages: Vec::new(),
                    ndk: std::env::var_os("ANDROID_NDK_LATEST_HOME").map(PathBuf::from),
                    time_limit: limit,
                };
                rows.extend(
                    check(&req, run, clock, &mut |_| {})
                        .into_iter()
                        .map(|r| (repo.to_string(), r)),
                );
            }
        }
    }
    rows
}

/// `platform-all`: one run over every listed repo, for every target a runner serves.
#[derive(Args, Clone)]
pub struct PlatformAllArgs {
    /// The runner label (`macos-15`, `ubuntu-24.04`): every target of `data/platform-targets.toml` with this runner is checked.
    #[arg(long, required_unless_present = "print_runners")]
    runner: Option<String>,
    /// Print the distinct runners of the targets (JSON list, for the matrix of the workflow) and stop.
    #[arg(long)]
    print_runners: bool,
    /// The list file (default: the list embedded in this revision).
    #[arg(long)]
    list: Option<PathBuf>,
    /// Where the repos are cloned (reused when a folder is already there).
    #[arg(long, default_value = "platform-all-work")]
    work: PathBuf,
    /// No further repo target is started after this many minutes per target and step.
    #[arg(long, default_value_t = 120)]
    time_limit_minutes: u64,
    /// Also write the tables to this file.
    #[arg(long)]
    report: Option<PathBuf>,
}

/// Runs the command; the result is the exit code.
#[must_use]
pub fn run(a: &PlatformAllArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("fs-release platform-all: {e}");
            2
        }
    }
}

fn go(a: &PlatformAllArgs) -> Result<i32, String> {
    let targets = TargetList::parse(TARGETS)?;
    if a.print_runners {
        let mut runners: Vec<&str> = targets.target.iter().map(|t| t.runner.as_str()).collect();
        runners.dedup();
        runners.sort_unstable();
        runners.dedup();
        println!("{}", serde_json::json!(runners));
        return Ok(0);
    }
    let text = match &a.list {
        Some(p) => fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?,
        None => EMBEDDED.to_string(),
    };
    let list = RepoList::parse(&text)?;
    let runner = a.runner.as_deref().unwrap_or_default();
    let (sys, clock) = (SystemRunner::default(), SystemClock::new());
    let limit = Duration::from_secs(a.time_limit_minutes.saturating_mul(60));
    let (mut out, mut worst) = (String::new(), 0);
    for t in targets.target.iter().filter(|t| t.runner == runner) {
        for step in &t.steps {
            let rows = all_repos(&list, &sys, &clock, &a.work, &t.name, step, limit);
            let text = table(&list, &t.name, step, &rows);
            print!("{text}");
            out.push_str(&text);
            out.push('\n');
            worst = worst.max(exit_code(&rows));
        }
    }
    if let Some(p) = &a.report {
        fs::write(p, &out).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(worst)
}
