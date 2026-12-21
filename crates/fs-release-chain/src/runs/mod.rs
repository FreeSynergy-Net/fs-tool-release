//! Pattern: none (module list and re-exports of the run object of the build workflow).
//!
//! A run is the record that a piece of work is going on: its kind (a `build*` workflow), repo, branch, task and the facts of
//! steps 1-5 that leave no other trace. INTERIM: the store is a directory of TOML files; object-layer step 1 replaces it.

pub mod actions;
pub mod children;
mod command;
mod depends;
mod error;
mod family;
mod file_store;
mod id;
mod kind;
mod merge;
mod parts;
mod record;
mod result;
mod rules;
mod schedule;
mod store;
mod targets;
mod view;
mod what_is_it;

pub use children::ChildCx;
pub use command::{run, Action, RunsArgs};
pub use error::RunError;
pub use family::{Children, Planned, Why};
pub use file_store::FileRunStore;
pub use id::RunId;
pub use kind::{KindSet, RunKind};
pub use merge::{merge, target_count, Merged};
pub use parts::{KindOf, ObjectKind, UsedBy};
pub use record::RunRecord;
pub use result::{ErrorEntry, Head, TargetResult, Verdict};
pub use rules::{RunRules, WhatIsItRules};
pub use schedule::{Budget, DimensionWord, Moment};
pub use store::RunStore;
pub use targets::{DataTargets, Target, TargetSource};
pub use view::{ExtendState, NoteState, RunView};
pub use what_is_it::WhatIsIt;
