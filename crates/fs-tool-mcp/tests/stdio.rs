//! The real binary over stdin and stdout: start-up refusals and one conversation.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

mod support;

const BIN: &str = env!("CARGO_BIN_EXE_fs-tool-mcp");

#[test]
fn the_binary_refuses_to_start_without_its_files_or_with_a_run_folder_under_tmp() {
    let none = Command::new(BIN).output().unwrap();
    assert_eq!(none.status.code(), Some(2));
    let dir = support::work_dir("stdio-refuse");
    let allow = dir.join("allow.toml");
    std::fs::write(&allow, "").unwrap();
    let tmp = Command::new(BIN)
        .args(["--allow-list"])
        .arg(&allow)
        .args(["--run-dir", "/tmp/fs-mcp-never"])
        .output()
        .unwrap();
    assert_eq!(tmp.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&tmp.stderr).contains("/tmp"));
    assert!(!std::path::Path::new("/tmp/fs-mcp-never").exists());
}

#[test]
fn a_writing_workflow_without_a_bin_dir_stops_the_start() {
    let dir = support::work_dir("stdio-writes");
    let allow = dir.join("allow.toml");
    std::fs::write(&allow, "[[workflow]]\nname = \"w\"\ndescription = \"d\"\nrun = [\"x\"]\nwrites = true\nrequire_dry_run = false\n").unwrap();
    let out = Command::new(BIN)
        .args(["--allow-list"])
        .arg(&allow)
        .args(["--run-dir"])
        .arg(dir.join("runs"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--bin-dir"));
}

#[test]
fn one_conversation_over_stdio_lists_the_workflows() {
    let dir = support::work_dir("stdio-talk");
    let allow = dir.join("allow.toml");
    std::fs::write(
        &allow,
        "[[workflow]]\nname = \"echo\"\ndescription = \"d\"\nrun = [\"echo\", \"hi\"]\n",
    )
    .unwrap();
    let mut child = Command::new(BIN)
        .args(["--allow-list"])
        .arg(&allow)
        .args(["--run-dir"])
        .arg(dir.join("runs"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |request: Value| -> Value {
        writeln!(stdin, "{request}").unwrap();
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    assert_eq!(
        ask(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }))["result"]
            ["protocolVersion"],
        "2024-11-05"
    );
    let listed = ask(
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "workflow-list", "arguments": {} } }),
    );
    assert!(listed["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"echo\""));
    drop(stdin);
    assert!(child.wait().unwrap().success());
}
