//! Pattern: Value object (the argument groups of the flow commands: what to lift, which step, how far and with which verdict).

use std::path::PathBuf;

use clap::Args;
use fs_release_chain::approval::DEFAULT_KIND;

use crate::lift;

#[derive(Args, Clone)]
pub struct LiftArgs {
    /// Worktree of the repo.
    pub repo: PathBuf,
    /// Tag of fs-components, `vX.Y.Z`.
    #[arg(long)]
    pub components: Option<String>,
    /// Tag of fs-interfaces, `vX.Y.Z` (the same as `--repo fs-interfaces=vX.Y.Z`).
    #[arg(long)]
    pub interfaces: Option<String>,
    /// Tag of fs-types, `vX.Y.Z` (the same as `--repo fs-types=vX.Y.Z`): the dependency also moves from the repo fs-interfaces to the repo fs-types.
    #[arg(long)]
    pub types: Option<String>,
    /// A library and its tag, `NAME=vX.Y.Z`, repeatable: fs-components, fs-interfaces, fs-types, fs-objects, fs-rpc, fs-jscalendar.
    #[arg(long = "repo", value_name = "NAME=TAG")]
    pub repos: Vec<String>,
    /// Use the real tags on GitHub instead of the local-tags git config.
    #[arg(long)]
    pub online: bool,
    /// Commit the changed Cargo.toml files after green steps (the flow does).
    #[arg(long)]
    pub commit: bool,
    /// The fs-release checkout (scripts, `RUST_VERSION`).
    #[arg(long, default_value = ".")]
    pub release_dir: PathBuf,
    /// Throw-away git config for local tags.
    #[arg(long, default_value = lift::LOCAL_TAGS)]
    pub git_config: PathBuf,
}

#[derive(Args, Clone)]
pub struct StepArgs {
    /// Worktree of the repo.
    pub repo: PathBuf,
    /// The fs-release checkout (pre-approved list).
    #[arg(long, default_value = ".")]
    pub release_dir: PathBuf,
    #[command(flatten)]
    pub flow: FlowArgs,
}

#[derive(Args, Clone)]
pub struct FlowArgs {
    /// Release version without `v` (0.0.9).
    #[arg(long)]
    pub version: String,
    #[arg(long, default_value = "main")]
    pub base: String,
    /// Highest reach: local, shared or public.
    #[arg(long, default_value = "local")]
    pub reach: String,
    /// The review verdict file (first line `JA am <sha>`). There is no `--run-id` here: the runner kind halts in this command, only a kind without a run (`session-unproven`) can use the file.
    #[arg(long)]
    pub verdict: Option<PathBuf>,
    /// The kind of verdict `--verdict` is; only this kind is asked, an unknown one is RED. `session-unproven` proves nothing about its writer and reaches `shared` at most (a branch, never the tag, never the catalog).
    #[arg(long, default_value = DEFAULT_KIND)]
    pub verdict_kind: String,
}
