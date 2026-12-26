//! Pattern: Strategy (where the processes come from: `/proc` in a run, a table in a test).

use std::fs;

/// The question the walk asks of the machine.
pub trait Procs {
    /// The parent of a process.
    fn parent(&self, pid: u32) -> Option<u32>;
    /// The command name of a process.
    fn comm(&self, pid: u32) -> Option<String>;
}

/// `/proc` of this machine.
pub struct SystemProcs;

impl Procs for SystemProcs {
    fn parent(&self, pid: u32) -> Option<u32> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // `pid (comm) state ppid ...`: the comm may hold spaces and brackets, so the fields start after the LAST `)`
        let after = stat.rsplit_once(')')?.1;
        after.split_whitespace().nth(1)?.parse().ok()
    }

    fn comm(&self, pid: u32) -> Option<String> {
        Some(
            fs::read_to_string(format!("/proc/{pid}/comm"))
                .ok()?
                .trim()
                .to_string(),
        )
    }
}

/// The most parents the walk follows (a loop in the table ends it).
const HOPS: usize = 64;

/// The pid of the session: the given one, else the one of `CLAUDE_PID`, else the first process named `name` at or above `start`. A given or environment pid must be a
/// process named `name` itself (a recycled or wrong pid is no session).
///
/// # Errors
/// The reason: the pid names no such process, or no such process is above `start`.
pub fn find_pid(
    given: Option<u32>,
    env_pid: Option<&str>,
    start: u32,
    name: &str,
    procs: &dyn Procs,
) -> Result<u32, String> {
    let named = given.map(|p| ("--pid", p)).or_else(|| {
        env_pid
            .and_then(|v| v.trim().parse().ok())
            .map(|p| ("CLAUDE_PID", p))
    });
    if let Some((from, pid)) = named {
        return if procs.comm(pid).as_deref() == Some(name) {
            Ok(pid)
        } else {
            Err(format!("{from} {pid} names no process {name}"))
        };
    }
    let mut at = start;
    for _ in 0..HOPS {
        if procs.comm(at).as_deref() == Some(name) {
            return Ok(at);
        }
        match procs.parent(at) {
            Some(parent) if parent != 0 => at = parent,
            _ => break,
        }
    }
    Err(format!("no process named {name} above this one"))
}
