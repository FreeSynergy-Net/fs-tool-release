//! Pattern: Specification – the registry repo itself is asked: every planned `.crate` file has to be on its `main`.

use crate::index_repo::{self, INDEX_REPO};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{index_dryrun, Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// Reads the registry repo; publishes nothing.
pub struct CrateServed;

impl Step for CrateServed {
    fn meta(&self) -> Meta {
        Meta {
            name: "crate-served",
            risk: Risk::View,
            reach: Reach::Shared,
            preview: "fs-crates is asked for every planned .crate file of {{tag}}.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        if !index_repo::is_registry_crate(f.ctx, f.head)? {
            return Ok(Note::text(index_repo::not_a_crate(f.ctx)));
        }
        let planned = index_dryrun::planned(f)?;
        if let Some(p) = index_repo::missing(f.ctx, &planned)?.first() {
            return Err(Stop::red(format!("{} is not in {INDEX_REPO}", p.file())));
        }
        let files: Vec<String> = planned.iter().map(index_repo::Planned::file).collect();
        Ok(Note::text(format!(
            "served by {INDEX_REPO}: {}",
            files.join(", ")
        )))
    }
}
