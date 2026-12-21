//! Pattern: Command – `fs-release-chain publish`: the channel publish of the package repository as one command of our tool
//! (facts first, then ONE dispatch of the Repository workflow; every slug, name and number is data of `data/publish.toml`).

mod command;
mod dispatch;
mod fact;
mod facts;
mod flow;
mod key_ref;
mod repo_list;
mod repo_name;
mod report;
mod settings;

pub use command::{run, PublishArgs};
pub use dispatch::{dispatch_command, show, Dispatch};
pub use fact::Fact;
pub use facts::{Facts, RunInfo};
pub use flow::{execute, Inputs};
pub use key_ref::KeyRef;
pub use repo_list::RepoList;
pub use repo_name::RepoName;
pub use report::Report;
pub use settings::{Settings, SETTINGS_FILE};
