//! Pattern: none (module list and re-exports of the release chain library).
//!
//! The release chain as one command: gates, approval, push, wait-ci, merge-ff, tag, release, bump, sign, check, report.
//! Output of a run is one line: `DONE`, `HALT` (somebody else has to act) or `RED` (a check failed); exit 0, 10, 1.

pub mod approval;
pub mod args;
pub mod audit;
pub mod auto_push;
pub mod budget;
pub mod chain;
pub mod cli;
mod cli_latest_green;
mod cli_list;
mod cli_paths;
pub mod ctx;
pub mod evidence;
pub mod family;
pub mod frozen_conversion;
pub mod frozen_dependency;
pub mod frozen_registry_switch;
pub mod frozen_repos;
pub mod frozen_switch;
pub mod gh;
pub mod gh_branch;
pub mod gh_dispatch;
pub mod git;
pub mod green;
pub mod index_repo;
pub mod ledger;
pub mod meta;
pub mod observer;
pub mod order;
pub mod org_rule;
pub mod origin;
pub mod packages;
pub mod patch_local;
mod patch_local_run;
pub mod poll;
pub mod preapproved;
pub mod profile;
pub mod publish;
pub mod publishes;
pub mod reader;
pub mod registry;
pub mod repo_links;
mod repo_links_run;
pub mod repo_links_view;
pub mod runner;
pub mod runs;
pub mod scratch;
pub mod security_list;
pub mod status;
pub mod steps;
pub mod wait;

pub use ctx::{Ctx, Target, Timing};
