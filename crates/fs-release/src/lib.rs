//! Pattern: none (module list of `fs-release`).
//!
//! `fs-release lift <repo> --components vX --interfaces vY [--types vZ | --repo fs-objects=vW ...]` is one deterministic command (no LLM): lift the dependencies,
//! regenerate the lock, run the lock gate and the checks, write a report. `flow` goes on: review-request, tag, push.
//! Every unit of work is a [`task::Task`]; a later Serverless-Workflow file only has to name the same tasks.

pub mod address;
pub mod approval;
pub mod ci_cancel;
pub mod ci_tools;
pub mod cli;
mod cli_args;
pub mod crate_names;
pub mod english_names;
pub mod flow;
pub mod gate;
pub mod index_cmd;
pub mod lift;
pub mod neutral;
pub mod pin_chain;
mod pin_chain_text;
pub mod pin_deps;
pub mod platform_all;
pub mod platform_check;
pub mod platforms;
pub mod pointers;
pub mod program_code;
mod release_path;
pub mod repo_init;
mod repo_init_git;
mod repo_init_module;
pub mod sources;
pub mod task;
pub mod texts_fold;
pub mod texts_pack;
