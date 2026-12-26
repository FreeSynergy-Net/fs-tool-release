//! Pattern: Command (the one line "ready to clear", checked against what a script can see).
//!
//! `fs-ci announce --handoff <file> --name <NAME> --dir <context folder> [--window-seconds 900] [--max-bytes 30720]` checks the handoff file: it exists, is
//! not larger than the limit, and was written within the window; the percent is read from the context file of the own claude process (the reader of `read-context`), never typed. It then prints the exact one line
//! `<NAME> at NN %, handover written <path>, ready to clear`; the session sends that line itself (a script cannot call the session list, so the
//! name is the session's own and is not checked here). rc 0 = the line is printed, rc 1 = a check failed (the reason is on stderr, no line), rc 2 = bad input.

mod check;
mod run;

pub use check::{line, name_ok, verdict, Refusal};
pub use run::{run, AnnounceArgs};
