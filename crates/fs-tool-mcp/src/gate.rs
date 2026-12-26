//! The two guards of a writing workflow: the dry-run gate (a real run needs the id of a finished, successful dry run of the same parameters, used once, not
//! older than an hour) and the write lock (one writing run at a time).
//!
//! Pattern: Specification / Guard.

use crate::allow_list::Workflow;
use crate::runs::Store;
use crate::McpError;
use std::fs;
use std::io::Write;

/// How long a finished dry run stays good for the real run.
pub const DRY_RUN_VALID_SECONDS: u64 = 3600;

/// Applies the gate: nothing to do for a workflow that does not write or does not require a dry run; otherwise `after` must name the dry run.
///
/// # Errors
/// `dry-run-needed`, `dry-run-mismatch`, `dry-run-failed`, `dry-run-old`, `dry-run-used`.
pub fn pass(
    store: &Store,
    workflow: &Workflow,
    values: &[(String, String)],
    after: Option<&str>,
) -> Result<(), McpError> {
    if !workflow.writes || !workflow.require_dry_run {
        return Ok(());
    }
    let id = after.ok_or_else(|| McpError::new("dry-run-needed", "a real run of this workflow needs `after_dry_run`: the id of a finished dry run with the same parameters"))?;
    let meta = store.meta(id)?;
    if meta.workflow != workflow.name || !meta.dry_run || meta.params != values {
        return Err(McpError::new(
            "dry-run-mismatch",
            "that run is no dry run of this workflow with these parameters",
        ));
    }
    let status = store
        .status(id)
        .ok_or_else(|| McpError::new("dry-run-failed", "the dry run has not finished"))?;
    if status.exit_code != Some(0) {
        return Err(McpError::new(
            "dry-run-failed",
            "the dry run did not end with exit code 0",
        ));
    }
    if store
        .age_since_end(id)
        .is_none_or(|age| age > DRY_RUN_VALID_SECONDS)
    {
        return Err(McpError::new(
            "dry-run-old",
            "the dry run is older than an hour: run it again",
        ));
    }
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(store.dir(id)?.join("used"))
        .map(|_| ())
        .map_err(|_| {
            McpError::new(
                "dry-run-used",
                "that dry run was already used for a real run",
            )
        })
}

/// Takes the write lock; a lock whose process is gone (or that was never completed within two minutes) is taken over.
///
/// # Errors
/// `write-busy` while another writing run is going.
pub fn take_lock(store: &Store) -> Result<(), McpError> {
    let path = store.lock_path();
    for _ in 0..2 {
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                let _ = file.write_all(b"pending");
                return Ok(());
            }
            Err(_) if stale(&path) => {
                let _ = fs::remove_file(&path);
            }
            Err(_) => break,
        }
    }
    Err(McpError::new("write-busy", "another writing run is going"))
}

/// Writes the process id of the supervisor into the lock.
pub fn lock_owner(store: &Store, pid: u32) {
    let _ = fs::write(store.lock_path(), pid.to_string());
}

/// Gives the lock back.
pub fn release(store: &Store) {
    let _ = fs::remove_file(store.lock_path());
}

fn stale(path: &std::path::Path) -> bool {
    match fs::read_to_string(path)
        .ok()
        .and_then(|t| t.trim().parse::<u32>().ok())
    {
        Some(pid) => !alive(pid),
        None => fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_none_or(|age| age.as_secs() > 120),
    }
}

/// Whether a process with this id exists (Linux; elsewhere assumed to exist, so a lock is never taken over by mistake).
#[must_use]
pub fn alive(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    } else {
        true
    }
}
