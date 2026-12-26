//! Helpers of the tests: a fake workflow script, a server over a run folder inside the repository checkout (never /tmp), a driver for the supervisor.
// Every test file uses some of these, none uses all.
#![allow(dead_code, clippy::must_use_candidate, clippy::missing_panics_doc)]

use fs_tool_mcp::runs::Store;
use fs_tool_mcp::tools::Server;
use fs_tool_mcp::{allow_list, protocol};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A folder under the target folder of the crate (the tests never use /tmp).
pub fn work_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("{name}-{}", fs_tool_mcp::ids::new_run_id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A script that prints its arguments and exits with the code in its first argument if that is a number.
#[cfg(unix)]
pub fn fake_script(dir: &Path, name: &str, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

pub fn server(dir: &Path, allow: &str) -> Server {
    Server {
        workflows: allow_list::parse(allow).unwrap(),
        store: Store::open(&dir.join("runs")).unwrap(),
        bin_dir: Some(dir.to_path_buf()),
        supervisor: PathBuf::from(env!("CARGO_BIN_EXE_fs-tool-mcp")),
    }
}

/// One tool call through the protocol; returns `(is_error, the JSON of the text)`.
pub fn call(server: &Server, tool: &str, arguments: &Value) -> (bool, Value) {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": tool, "arguments": arguments } });
    let answer: Value =
        serde_json::from_str(&protocol::handle_line(server, &request.to_string()).unwrap())
            .unwrap();
    let result = &answer["result"];
    (
        result["isError"].as_bool().unwrap(),
        serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap(),
    )
}

/// Waits until the run has ended and returns its status.
pub fn wait_done(server: &Server, id: &str) -> Value {
    for _ in 0..200 {
        let (_, status) = call(server, "workflow-run-status", &json!({ "run_id": id }));
        if status["state"] == "exited" {
            return status;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the run did not end");
}

/// The workflows of the run tests and their fake programs.
#[cfg(unix)]
pub const RUN_ALLOW: &str = r#"
[[workflow]]
name = "echo"
description = "prints"
run = ["echo-script", "{word}"]
[[workflow.param]]
name = "word"
kind = "word"

[[workflow]]
name = "fail"
description = "exits 3"
run = ["fail-script"]

[[workflow]]
name = "flood"
description = "writes more than the cap"
run = ["flood-script"]

[[workflow]]
name = "push"
description = "writes"
writes = true
run = ["push-script", "{repo}", "{n}"]
dry_run = ["push-script", "--dry-run", "{repo}", "{n}"]
[[workflow.param]]
name = "repo"
kind = "word"
[[workflow.param]]
name = "n"
kind = "number"

[[workflow]]
name = "slow-push"
description = "writes slowly"
writes = true
require_dry_run = false
run = ["slow-script"]
"#;

#[cfg(unix)]
pub fn setup(name: &str) -> (std::path::PathBuf, fs_tool_mcp::tools::Server) {
    let dir = work_dir(name);
    fake_script(&dir, "echo-script", "echo \"got $1\"");
    fake_script(&dir, "fail-script", "echo failing; exit 3");
    fake_script(
        &dir,
        "flood-script",
        "head -c 6000000 /dev/zero | tr '\\0' x; sleep 5",
    );
    fake_script(&dir, "push-script", "echo \"push $@\"");
    fake_script(&dir, "slow-script", "sleep 2; echo done");
    let s = server(&dir, RUN_ALLOW);
    (dir, s)
}

#[cfg(unix)]
pub fn run_id(v: &serde_json::Value) -> String {
    v["run_id"].as_str().unwrap().to_owned()
}
