//! Pattern: Guard (before anything is landed or tagged, the real index scan and apply run on throw-away copies; red blocks).

use std::fs;

use crate::git::short;
use crate::index_repo::{self, Planned};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};
use fs_tool_sys::sys::Cmd;

/// Data key of the run log: the planned lines, one per line. `index-run` and `crate-served` read it.
const PLANNED: &str = "planned";
const GREEN: &str = "index-dryrun GREEN";

/// Runs `scripts/index-dryrun.sh` of the release repo for the tag that does not exist yet.
pub struct IndexDryrun;

/// What the dry run of this head planned.
///
/// # Errors
/// [`Stop::Red`] when no dry run of this head is in the run log.
pub(super) fn planned(f: &Frame) -> Result<Vec<Planned>, Stop> {
    let list: Vec<Planned> = f
        .ledger
        .last_ok("index-dryrun", f.head)
        .and_then(|e| e.data.get(PLANNED).cloned())
        .map_or_else(Vec::new, |t| t.lines().filter_map(Planned::parse).collect());
    if list.is_empty() {
        return Err(Stop::red(format!(
            "no planned crates for {} in the run log: run step index-dryrun first",
            short(f.head)
        )));
    }
    Ok(list)
}

/// The guard `Tag` calls: a registry crate is tagged only after a green dry run of this head, so neither `step tag` nor the
/// release chain goes around it.
pub(super) fn require(f: &Frame) -> Result<(), Stop> {
    if index_repo::is_registry_crate(f.ctx, f.head)? {
        planned(f)?;
    }
    Ok(())
}

impl Step for IndexDryrun {
    fn meta(&self) -> Meta {
        Meta {
            name: "index-dryrun",
            risk: Risk::View,
            reach: Reach::Local,
            preview: "The index run for {{tag}} of {{repo}} is tried on throw-away copies; nothing is pushed.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        let t = &f.ctx.target;
        if !index_repo::is_registry_crate(f.ctx, f.head)? {
            return Ok(Note::text(index_repo::not_a_crate(f.ctx)));
        }
        // Green once for this head: after the index took the tag a second dry run would plan nothing.
        if let Some(e) = f.ledger.last_ok("index-dryrun", f.head) {
            if let Some(lines) = e.data.get(PLANNED) {
                return Ok(Note::text(e.detail.clone()).with(PLANNED, lines.clone()));
            }
        }
        let script = fs::canonicalize(t.release_dir.join("scripts/index-dryrun.sh"))
            .map_err(|e| Stop::red(format!("scripts/index-dryrun.sh: {e}")))?;
        let repo = fs::canonicalize(&t.repo_dir)?;
        let mut argv = t.wrapper.clone();
        argv.extend(["bash".into(), script.display().to_string()]);
        argv.extend([repo.display().to_string(), t.tag(), f.head.to_string()]);
        let program = argv.remove(0);
        let o = f.ctx.runner.run(&Cmd {
            program,
            args: argv,
            cwd: Some(t.release_dir.clone()),
            ..Cmd::default()
        })?;
        fs::create_dir_all(&t.state_dir)?;
        let log = t
            .state_dir
            .join(format!("index-dryrun-{}.log", short(f.head)));
        fs::write(&log, format!("{}\n{}", o.stdout, o.stderr))?;
        if !o.ok() || !o.stdout.lines().any(|l| l.starts_with(GREEN)) {
            return Err(Stop::red(format!(
                "index dry run of {} is not green ({}): {}",
                t.tag(),
                log.display(),
                o.first_error()
            )));
        }
        let lines: Vec<&str> = o
            .stdout
            .lines()
            .filter(|l| Planned::parse(l).is_some())
            .collect();
        if lines.is_empty() {
            return Err(Stop::red(format!(
                "index dry run is green but names no planned crate ({})",
                log.display()
            )));
        }
        Ok(Note::text(format!(
            "index dry run green for {}: {} crate(s) planned",
            t.tag(),
            lines.len()
        ))
        .with(PLANNED, lines.join("\n")))
    }
}
