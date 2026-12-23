//! Pattern: Value object (everything one run knows: where, which version, how far it may reach, which clock and runner).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::Duration;

use crate::approval::{Ack, DEFAULT_KIND};
use crate::meta::Reach;
use crate::reader::ReaderProfile;
use fs_tool_sys::sys::{Clock, Runner};

/// The GitHub rate limit is tight: never more than one run query per this time.
pub const MIN_POLL: Duration = Duration::from_secs(30);

/// Waiting rules for everything that polls GitHub.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// First wait between two run queries; grows by half each time up to `poll_max`.
    pub poll: Duration,
    pub poll_max: Duration,
    /// No run shows up for the commit at all: halt after this.
    pub start_limit: Duration,
    /// Runs exist but all only queue (no job started): halt after this.
    pub queue_limit: Duration,
    /// Whole wait of one step: halt after this.
    pub total_limit: Duration,
}

impl Timing {
    /// The values the tool uses for real. The poll time can only be raised, never lowered below [`MIN_POLL`].
    #[must_use]
    pub fn standard() -> Timing {
        Timing {
            poll: MIN_POLL,
            poll_max: Duration::from_secs(120),
            start_limit: Duration::from_mins(10),
            queue_limit: Duration::from_mins(20),
            total_limit: Duration::from_mins(90),
        }
    }
}

/// What a run is about.
#[derive(Debug, Clone)]
pub struct Target {
    /// Worktree of the branch to release (never the main checkout).
    pub repo_dir: PathBuf,
    /// `Owner/name` on GitHub.
    pub slug: String,
    pub branch: String,
    /// Branch that gets the fast-forward (`main`).
    pub base: String,
    /// Version without `v`, e.g. `0.0.9`.
    pub version: String,
    /// The release repo checkout (scripts, signing key); the chain file lives in its `chains/`.
    pub release_dir: PathBuf,
    /// Checkout of the catalog repo used for the bump, and its slug.
    pub catalog_dir: Option<PathBuf>,
    pub catalog_slug: String,
    /// The review verdict file (`--verdict`) and the run id of the review run (`--run-id`); the approval is proven from them.
    pub verdict: Option<PathBuf>,
    pub run_id: Option<String>,
    /// The folder of the runner (`api-kosten.log`, `out-*.json`) that `fs-release check-approval` reads.
    pub runner_dir: PathBuf,
    /// The commit the caller says is to be released (`--head`); `head-ff` demands the clone is at it.
    pub head: Option<String>,
    /// `--first-chain-ok`: the person knows that this is the FIRST release chain of the repo (the first tag is never set on a guess).
    pub first_chain_ok: bool,
    /// Now as unix seconds.
    pub now_secs: i64,
    /// Append-only audit log of publications.
    pub audit_log: PathBuf,
    /// Test mode of the gates (a fake wrapper stands in for them): nothing may be published and nothing is remembered as green.
    pub fake: bool,
    /// Where the run log and the report go.
    pub state_dir: PathBuf,
    /// Published as pre-release (versions 0.0.N are).
    pub prerelease: bool,
    /// Program (and arguments) put in front of the heavy gate run, e.g. the shared build-slot script.
    pub wrapper: Vec<String>,
    /// A per-crate release: the tag is `<crate>-v<version>` (ONE crate of a workspace with its own versions); `None` = the lockstep tag `v<version>`.
    pub krate: Option<String>,
}

impl Target {
    /// The release tag: `v` plus version, or `<crate>-v` plus version for a per-crate release.
    #[must_use]
    pub fn tag(&self) -> String {
        match &self.krate {
            Some(k) => format!("{k}-v{}", self.version),
            None => format!("v{}", self.version),
        }
    }
}

/// What the GitHub reader needs to count and cache a read of this run (set by the command line; a test leaves it out and keeps the plain `gh` calls).
#[derive(Debug, Clone)]
pub struct ReaderSetup {
    pub profile: ReaderProfile,
    /// The private state folder (records, cache, budget note).
    pub dir: PathBuf,
    /// The session name for the records (`FS_SESSION`).
    pub session: String,
}

/// The run context handed to every command.
pub struct Ctx<'a> {
    pub target: Target,
    /// Highest reach this run may touch.
    pub reach: Reach,
    /// The kind of verdict this run names (`--verdict-kind`); only that kind is asked for the approval.
    pub verdict_kind: String,
    /// Commits acknowledged by hand (`--ack`), read only by a kind that judges coverage.
    pub acks: Vec<Ack>,
    pub timing: Timing,
    pub runner: &'a dyn Runner,
    pub clock: &'a dyn Clock,
    /// When the last GitHub run query went out (for the rate limit).
    pub last_query: Cell<Option<Duration>>,
    /// Audit lines written during this run (for the output).
    pub audit: RefCell<Vec<String>>,
    /// When set, the run lists go through the counted, cached reader instead of a plain `gh run list`.
    pub reader: Option<ReaderSetup>,
}

impl<'a> Ctx<'a> {
    #[must_use]
    pub fn new(
        target: Target,
        reach: Reach,
        timing: Timing,
        runner: &'a dyn Runner,
        clock: &'a dyn Clock,
    ) -> Ctx<'a> {
        Ctx {
            target,
            reach,
            verdict_kind: DEFAULT_KIND.to_string(),
            acks: Vec::new(),
            timing,
            runner,
            clock,
            last_query: Cell::new(None),
            audit: RefCell::new(Vec::new()),
            reader: None,
        }
    }

    /// The same context with the GitHub reader on.
    #[must_use]
    pub fn with_reader(mut self, setup: ReaderSetup) -> Ctx<'a> {
        self.reader = Some(setup);
        self
    }
}
