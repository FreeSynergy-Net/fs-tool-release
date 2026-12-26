//! The protocol: framing, the tool list, refusals as results.

mod support;

use fs_tool_mcp::protocol::handle_line;
use serde_json::{json, Value};

const ALLOW: &str = "[[workflow]]\nname = \"echo\"\ndescription = \"prints\"\nrun = [\"echo-script\", \"{word}\"]\n[[workflow.param]]\nname = \"word\"\nkind = \"word\"\n";

fn answer(server: &fs_tool_mcp::tools::Server, request: &Value) -> Value {
    serde_json::from_str(&handle_line(server, &request.to_string()).unwrap()).unwrap()
}

#[test]
fn initialize_ping_and_the_five_tools() {
    let dir = support::work_dir("protocol");
    let server = support::server(&dir, ALLOW);
    let init = answer(
        &server,
        &json!({ "jsonrpc": "2.0", "id": 7, "method": "initialize", "params": {} }),
    );
    assert_eq!(
        (
            init["id"].clone(),
            init["result"]["serverInfo"]["name"].clone()
        ),
        (json!(7), json!("fs-tool-mcp"))
    );
    assert_eq!(
        answer(
            &server,
            &json!({ "jsonrpc": "2.0", "id": 8, "method": "ping" })
        )["result"],
        json!({})
    );
    let list = answer(
        &server,
        &json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/list" }),
    );
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "workflow-list",
            "workflow-get",
            "workflow-run",
            "workflow-run-status",
            "workflow-run-log"
        ]
    );
}

#[test]
fn a_notification_and_an_empty_line_get_no_answer_and_bad_input_gets_an_error() {
    let dir = support::work_dir("protocol-bad");
    let server = support::server(&dir, ALLOW);
    assert!(handle_line(&server, "").is_none());
    assert!(handle_line(
        &server,
        &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string()
    )
    .is_none());
    let parse: Value = serde_json::from_str(&handle_line(&server, "{not json").unwrap()).unwrap();
    assert_eq!(parse["error"]["code"], -32700);
    assert_eq!(
        answer(
            &server,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "nope" })
        )["error"]["code"],
        -32601
    );
}

#[test]
fn list_get_and_an_unknown_tool_or_workflow() {
    let dir = support::work_dir("protocol-list");
    let server = support::server(&dir, ALLOW);
    let (error, list) = support::call(&server, "workflow-list", &json!({ "caller": "test" }));
    assert!(!error);
    assert_eq!(
        (
            list[0]["name"].clone(),
            list[0]["writes"].clone(),
            list[0]["params"][0]["kind"].clone()
        ),
        (json!("echo"), json!(false), json!("word"))
    );
    assert!(!support::call(&server, "workflow-get", &json!({ "name": "echo" })).0);
    assert_eq!(
        support::call(&server, "workflow-get", &json!({ "name": "nope" })).1["code"],
        "workflow-unknown"
    );
    assert_eq!(
        support::call(&server, "workflow-delete", &json!({})).1["code"],
        "tool-unknown"
    );
}
