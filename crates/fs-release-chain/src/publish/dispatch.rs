//! Pattern: Builder – the one `gh workflow run` call of the publish (the only write of the command), built from facts and data.

use super::{KeyRef, RepoList, Settings};
use fs_tool_sys::sys::Cmd;

/// What is dispatched: the list, the key and the deploy flag.
pub struct Dispatch<'a> {
    pub settings: &'a Settings,
    pub list: &'a RepoList,
    pub key_ref: &'a KeyRef,
}

/// The command that starts the workflow of the Repository on its branch with the three inputs.
#[must_use]
pub fn dispatch_command(d: &Dispatch) -> Cmd {
    let s = d.settings;
    let input = |name: &str, value: String| ["-f".to_owned(), format!("{name}={value}")];
    let mut args: Vec<String> = [
        "workflow",
        "run",
        s.workflow.as_str(),
        "-R",
        &s.repository,
        "--ref",
        &s.git_ref,
    ]
    .iter()
    .map(|a| (*a).to_owned())
    .collect();
    args.extend(input("repos", d.list.joined()));
    args.extend(input("key_ref", d.key_ref.as_str().to_owned()));
    args.extend(input("deploy", s.deploy.to_string()));
    Cmd {
        program: "gh".into(),
        args,
        ..Cmd::default()
    }
}

/// The command as one line for a dry run.
#[must_use]
pub fn show(cmd: &Cmd) -> String {
    format!("{} {}", cmd.program, cmd.args.join(" "))
}
