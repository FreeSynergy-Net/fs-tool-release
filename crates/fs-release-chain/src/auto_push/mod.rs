//! Pattern: Facade – `auto-push`: the newest rowed head of every repo goes to the decision of `plan`; in this head only the DRY RUN exists (it reads, decides and prints; it changes no ref, no file of a repo
//! and no tag). Never tags, never touches a release gate or environment.

mod candidates;
mod class;
mod gather;
mod go;
mod limit;
mod plan;
mod run;

pub use candidates::{grants_landing, newest_per_repo, Candidate};
pub use class::{changes_from_name_status, mark_loosened, rows_needed};
pub use go::{utc_secs, Action, Go, GO_FILE};
pub use limit::{room, updates_in_events, updates_in_log, Limit};
pub use plan::{decide, pre, Decision, Facts, UPDATES_PER_LANDING};
pub use run::{run, AutoArgs};
