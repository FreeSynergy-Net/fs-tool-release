//! Pattern: Command (the own context fill of a session, read from the file the statusline script writes for the claude process of that session).
//!
//! `fs-ci read-context --dir <context folder> [--pid N] [--stale-seconds S]` answers one JSON line: `state` is `ok` (with `percent`, `pid`, `session`, `age_seconds`) or
//! `unknown` (with `reason`): the file is missing, older than the stale limit (the folder holds many files and pids are reused), has no number, or no `claude` process
//! was found. The pid is the given one, else `CLAUDE_PID`, else the first process named `claude` among the parents of this process; never a session id taken from a path.
//! `unknown` is an answer (rc 0), never a guess; rc 2 = bad input. The rules live in `file` (what a file says) and `pid` (whose file it is).

mod file;
mod pid;
mod run;

pub use file::{answer, parse_line, Answer};
pub use pid::{find_pid, Procs, SystemProcs};
pub use run::{run, ReadContextArgs};
