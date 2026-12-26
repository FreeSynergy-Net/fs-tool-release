//! Pattern: Facade – `auto-push`: the newest rowed head of every repo goes to the decision of `plan`; in this head only the DRY RUN exists (it reads, decides and prints; it pushes nothing and makes no local branch and
//! no tag; it does `git fetch`, which writes the remote-tracking refs and `FETCH_HEAD` of the worktree). Never tags, never touches a release gate or environment.
//!
//! KNOWN LIMIT (threat model): every session writes the verdict file and the go file as the same user, so rows and go entries are NOT authenticated; the tool guards against mistakes, not against a session that
//! forges a row. The user's decision is to go forward with that limit. Hardening for the live mode (cards in CHECKLIST.md): read both files from a git-tracked commit and write their digests into the update log
//! so every change is visible afterwards, and later a go file only the user can write (signed).

mod candidates;
mod class;
mod gather;
mod go;
mod limit;
mod plan;
mod run;

pub use candidates::{grants_landing, newest_per_repo, plain_landing, Candidate};
pub use class::{changes_from_name_status, mark_loosened, rows_needed};
pub use go::{utc_secs, Action, Go, GO_FILE};
pub use limit::{room, updates_in_events, updates_in_log, Limit};
pub use plan::{decide, pre, Decision, Facts, UPDATES_PER_LANDING};
pub use run::{run, AutoArgs};
