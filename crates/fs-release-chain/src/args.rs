//! Pattern: Value object (the options every command of the command line shares, read once by clap).

use std::path::PathBuf;

use clap::Args;

use crate::approval::{Ack, DEFAULT_KIND};

#[derive(Args, Clone)]
pub struct Common {
    /// Release version without `v` (0.0.9); not needed for `ff` (no tag).
    #[arg(long, default_value = "")]
    pub version: String,
    /// A per-crate release: the tag is `<crate>-v<version>` (the crate name exactly as in its manifest); empty = the lockstep tag `v<version>`.
    #[arg(long = "crate")]
    pub krate: Option<String>,
    /// The person knows this is the FIRST release chain of the repo (the first tag halts without it).
    #[arg(long, alias = "erstkette-ok")]
    pub first_chain_ok: bool,
    /// Worktree of the branch to release.
    #[arg(long, default_value = ".")]
    pub repo_dir: PathBuf,
    /// Owner/name on GitHub; default: from the `origin` URL.
    #[arg(long)]
    pub slug: Option<String>,
    /// Branch to release; default: the one checked out.
    #[arg(long)]
    pub branch: Option<String>,
    #[arg(long, default_value = "main")]
    pub base: String,
    /// The release repo checkout (scripts, signing key, chains).
    #[arg(long, default_value = ".")]
    pub release_dir: PathBuf,
    #[arg(long)]
    pub chain: Option<PathBuf>,
    /// Checkout of the catalog repo (for bump, sign, check).
    #[arg(long)]
    pub catalog: Option<PathBuf>,
    #[arg(long, default_value = "FreeSynergy-Net/Catalog")]
    pub catalog_slug: String,
    #[arg(long)]
    pub state_dir: Option<PathBuf>,
    /// Highest reach this run may touch: local, shared or public.
    #[arg(long, default_value = "local")]
    pub reach: String,
    /// TEST MODE ONLY: replaces the build-slot wrapper of the gates by this command (words split at spaces). The run is then
    /// marked FAKE, cannot publish (needs `--reach local`) and its gates count for nothing.
    #[arg(long)]
    pub fake_wrap: Option<String>,
    /// Seconds between GitHub run queries; values below 30 are raised to 30.
    #[arg(long, default_value_t = 30)]
    pub poll_secs: u64,
    /// The review verdict file (`review-<topic>-opus.md`, first line `JA am <sha>`).
    #[arg(long)]
    pub verdict: Option<PathBuf>,
    /// The kind of verdict `--verdict` is; only this kind is asked, an unknown one is RED.
    #[arg(long, default_value = DEFAULT_KIND)]
    pub verdict_kind: String,
    /// Only for `advisor-rows-unproven`: a commit of `base..head` no row covers, named on purpose, `<sha>=<reason>`
    /// (repeatable). It never stands in for the YES of the head.
    #[arg(long = "ack", value_parser = Ack::parse)]
    pub acks: Vec<Ack>,
    /// The run id of the review run (last column of the runner's cost log).
    #[arg(long)]
    pub run_id: Option<String>,
    /// The full sha that is to be released; `head-ff` stops when the clone is somewhere else.
    #[arg(long)]
    pub head: Option<String>,
    /// The directory of the run files (BW-3); default: `dir` of `data/runs.toml`.
    #[arg(long)]
    pub runs_dir: Option<PathBuf>,
    /// Publish the release as a full release, not a pre-release.
    #[arg(long)]
    pub full_release: bool,
}

impl Common {
    /// The options of a read-only look at a clone: every other option at its command-line default.
    ///
    /// # Panics
    /// Never in practice: the defaults parse.
    #[must_use]
    pub fn for_look(repo_dir: PathBuf, release_dir: PathBuf, runs_dir: Option<PathBuf>) -> Common {
        #[derive(clap::Parser)]
        struct Defaults {
            #[command(flatten)]
            common: Common,
        }
        let mut common = <Defaults as clap::Parser>::parse_from(["defaults"]).common;
        common.repo_dir = repo_dir;
        common.release_dir = release_dir;
        common.runs_dir = runs_dir;
        common
    }
}
