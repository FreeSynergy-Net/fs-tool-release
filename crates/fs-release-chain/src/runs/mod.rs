//! Pattern: none (module list and re-exports of the run object of the build workflow).
//!
//! A run is the record that a piece of work is going on: its kind (a `build*` workflow), repo, branch, task and the facts of
//! steps 1-5 that leave no other trace. INTERIM: the store is a directory of TOML files; object-layer step 1 replaces it.

pub mod actions;
mod command;
mod error;
mod file_store;
mod id;
mod kind;
mod parts;
mod record;
mod rules;
mod store;
mod view;
mod what_is_it;

pub use command::{run, Action, RunsArgs};
pub use error::RunError;
pub use file_store::FileRunStore;
pub use id::RunId;
pub use kind::{KindSet, RunKind};
pub use parts::{KindOf, ObjectKind, UsedBy};
pub use record::RunRecord;
pub use rules::{RunRules, WhatIsItRules};
pub use store::RunStore;
pub use view::{ExtendState, NoteState, RunView};
pub use what_is_it::WhatIsIt;
