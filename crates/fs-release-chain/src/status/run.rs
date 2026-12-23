//! Pattern: Facade – the command `status <repo> <branch>`: reads the data files and the facts, projects, prints.

use crate::args::Common;
use crate::cli::build_target;
use crate::ctx::{Ctx, Timing};
use crate::meta::Reach;
use crate::runs::RunView;
use crate::status::facts::Facts;
use crate::status::words::Words;
use crate::status::{steps, Status};
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::sys::{SystemClock, SystemRunner};

/// The steps file, relative to the release checkout (`--release-dir`).
const STEPS_FILE: &str = "data/build-status-steps.toml";
/// The words file, relative to the release checkout.
pub(crate) const WORDS_FILE: &str = "data/build-status-words.toml";

/// What the command line asks for.
pub struct Request<'a> {
    pub common: &'a Common,
    /// The repo name asked for; it has to be the repo of the clone (`--repo-dir`).
    pub repo: &'a str,
    pub branch: &'a str,
    pub language: &'a str,
    pub format: Format,
}

/// What the command prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Markdown,
    Json,
}

impl Format {
    /// The format the flags ask for (the flags exclude each other on the command line).
    #[must_use]
    pub fn of(markdown: bool, json: bool) -> Format {
        match (markdown, json) {
            (_, true) => Format::Json,
            (true, false) => Format::Markdown,
            (false, false) => Format::Text,
        }
    }

    /// The status in this format.
    #[must_use]
    pub fn render(self, status: &Status) -> String {
        match self {
            Format::Text => status.text(),
            Format::Markdown => status.markdown(),
            Format::Json => format!("{}\n", status.json()),
        }
    }
}

/// Builds the status of a real branch from the real facts.
///
/// # Errors
/// A sentence when the clone is another repo, a data file is missing, or the remote cannot be asked.
pub fn read(ask: &Request, runner: &SystemRunner, clock: &SystemClock) -> Result<Status, String> {
    let mut common_with_branch = ask.common.clone();
    common_with_branch.branch = Some(ask.branch.to_string());
    let target = build_target(&common_with_branch, runner)?;
    if fs_tool_sys::slug::name(&target.slug) != fs_tool_sys::slug::name(ask.repo) {
        return Err(format!(
            "{} is a clone of {}, not of {}",
            target.repo_dir.display(),
            target.slug,
            ask.repo
        ));
    }
    let release = target.release_dir.clone();
    let specs = steps::load(&release.join(STEPS_FILE))?;
    let words = Words::load(&release.join(WORDS_FILE), ask.language)?;
    let slug = target.slug.clone();
    let ctx = Ctx::new(target, Reach::Local, Timing::standard(), runner, clock);
    let mut facts = Facts::read(&ctx).map_err(|stop| match stop {
        Stop::Red { line } => line,
        Stop::Halt { reason, needs } => format!("{reason}: {needs}"),
    })?;
    facts.run = RunView::read(&release, ask.common.runs_dir.as_deref(), &slug, ask.branch)
        .map_err(|e| e.say(&words))?;
    Status::project(&slug, ask.branch, &specs, &facts, &words)
}

/// Runs the command and returns the exit code (0 when printed, 1 when it could not be read).
#[must_use]
pub fn print(ask: &Request) -> i32 {
    match read(ask, &SystemRunner::default(), &SystemClock::new()) {
        Ok(status) => {
            print!("{}", ask.format.render(&status));
            0
        }
        Err(why) => {
            println!("RED status {why}");
            1
        }
    }
}
