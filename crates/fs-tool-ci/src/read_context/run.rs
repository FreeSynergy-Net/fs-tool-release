//! Pattern: Command (the arguments and the run of `read-context`).

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use clap::Args;

use super::file::{answer, Answer};
use super::pid::{find_pid, SystemProcs};

/// Arguments of `read-context`.
#[derive(Args, Debug, Clone)]
pub struct ReadContextArgs {
    /// The folder the statusline script writes (`pid-<pid>.txt` per claude process).
    #[arg(long)]
    pub dir: PathBuf,
    /// The pid of the session; else `CLAUDE_PID`, else the first `claude` among the parents of this process.
    #[arg(long)]
    pub pid: Option<u32>,
    /// A file older than this is `unknown` (the folder holds many files and pids are reused).
    #[arg(long, default_value_t = 180)]
    pub stale_seconds: u64,
    /// The command name of the claude process.
    #[arg(long, default_value = "claude")]
    pub process_name: String,
}

/// Runs the command: one JSON line, rc 0 for an answer (also `unknown`), rc 2 for a folder that does not exist.
#[must_use]
pub fn run(a: &ReadContextArgs) -> i32 {
    if !a.dir.is_dir() {
        eprintln!("read-context: {} is no folder", a.dir.display());
        return 2;
    }
    let env_pid = std::env::var("CLAUDE_PID").ok();
    let found = find_pid(
        a.pid,
        env_pid.as_deref(),
        std::process::id(),
        &a.process_name,
        &SystemProcs,
    );
    let out = match found {
        Some(pid) => answer(
            &a.dir,
            pid,
            Duration::from_secs(a.stale_seconds),
            SystemTime::now(),
        ),
        None => Answer::Unknown {
            reason: format!("no process named {} above this one", a.process_name),
        },
    };
    println!("{}", out.json());
    0
}
