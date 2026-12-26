//! Pattern: Command (the arguments and the run of `announce`).

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use clap::Args;

use super::check::{line, name_ok, verdict};
use crate::read_context::{answer, find_pid, Answer, SystemProcs};

/// Arguments of `announce`.
#[derive(Args, Debug, Clone)]
pub struct AnnounceArgs {
    /// The handoff file the session wrote.
    #[arg(long)]
    pub handoff: PathBuf,
    /// The own session name (first line of the session list; not checked here).
    #[arg(long)]
    pub name: String,
    /// The folder the statusline script writes; the percent is read from the file of the own claude process, never typed.
    #[arg(long)]
    pub dir: PathBuf,
    /// The pid of the session; else `CLAUDE_PID`, else the first `claude` among the parents of this process.
    #[arg(long)]
    pub pid: Option<u32>,
    /// A context file older than this is `unknown` (no line is printed then).
    #[arg(long, default_value_t = 180)]
    pub stale_seconds: u64,
    /// The handoff must have been written at most this long ago.
    #[arg(long, default_value_t = 900)]
    pub window_seconds: u64,
    /// The size limit of a handoff in bytes.
    #[arg(long, default_value_t = 30 * 1024)]
    pub max_bytes: u64,
}

/// Runs the command: the line on stdout (rc 0), or the reason on stderr (rc 1); rc 2 for a bad name or a folder that does not exist.
#[must_use]
pub fn run(a: &AnnounceArgs) -> i32 {
    if !name_ok(&a.name) {
        eprintln!("announce: --name is empty or holds a control character");
        return 2;
    }
    if !a.dir.is_dir() {
        eprintln!("announce: {} is no folder", a.dir.display());
        return 2;
    }
    let now = SystemTime::now();
    if let Err(r) = verdict(
        &a.handoff,
        a.max_bytes,
        Duration::from_secs(a.window_seconds),
        now,
    ) {
        eprintln!("announce: {r}");
        return 1;
    }
    let env_pid = std::env::var("CLAUDE_PID").ok();
    let pid = match find_pid(
        a.pid,
        env_pid.as_deref(),
        std::process::id(),
        "claude",
        &SystemProcs,
    ) {
        Ok(p) => p,
        Err(reason) => {
            eprintln!("announce: context unknown: {reason}");
            return 1;
        }
    };
    match answer(&a.dir, pid, Duration::from_secs(a.stale_seconds), now) {
        Answer::Ok { percent, .. } => {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let shown = percent.clamp(0.0, 100.0).round() as u64;
            println!("{}", line(&a.name, shown, &a.handoff));
            0
        }
        Answer::Unknown { reason } => {
            eprintln!("announce: context unknown: {reason}");
            1
        }
    }
}
