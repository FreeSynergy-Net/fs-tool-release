//! Pattern: none (module list of `fs-release`).
//!
//! `fs-release` is the release half of the tool: `lift <repo> --components vX --interfaces vY [--types vZ | --repo fs-objects=vW ...]` is one deterministic command (no LLM): lift the dependencies,
//! regenerate the lock, run the lock gate and the checks, write a report. `flow` goes on: review-request, tag, push. `index` builds the registry index.
//! The CI half (the gates and checks a caller runs) is the crate `fs-ci`; this crate depends on it, never the other way round.
//! Every unit of work is a [`fs_tool_ci::task::Task`]; a later Serverless-Workflow file only has to name the same tasks.

pub mod cli;
mod cli_args;
pub mod flow;
pub mod index_cmd;
pub mod lift;
