//! The MCP protocol over lines: JSON-RPC 2.0, one message per line. Handles `initialize`, `ping`, `tools/list` and `tools/call`; a notification gets no answer.
//!
//! Pattern: Command dispatcher.

use crate::tools::Server;
use crate::McpError;
use serde_json::{json, Map, Value};

const PROTOCOL_VERSION: &str = "2024-11-05";

/// Answers one line, `None` for a notification or an empty line.
#[must_use]
pub fn handle_line(server: &Server, line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let Ok(request) = serde_json::from_str::<Value>(line) else {
        return Some(error_reply(&Value::Null, -32700, "parse error"));
    };
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request
        .get("params")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let id = request.get("id").cloned()?;
    Some(match method {
        "initialize" => reply(
            &id,
            &json!({ "protocolVersion": PROTOCOL_VERSION, "capabilities": { "tools": {} }, "serverInfo": { "name": "fs-tool-mcp", "version": env!("CARGO_PKG_VERSION") } }),
        ),
        "ping" => reply(&id, &json!({})),
        "tools/list" => reply(&id, &json!({ "tools": tool_list() })),
        "tools/call" => reply(&id, &call(server, &params)),
        _ => error_reply(&id, -32601, "method not found"),
    })
}

fn call(server: &Server, params: &Map<String, Value>) -> Value {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("");
    let args = params
        .get("arguments")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    match dispatch(server, name, &args) {
        Ok(value) => {
            json!({ "content": [{ "type": "text", "text": value.to_string() }], "isError": false })
        }
        Err(e) => {
            json!({ "content": [{ "type": "text", "text": json!({ "code": e.code, "message": e.message }).to_string() }], "isError": true })
        }
    }
}

fn dispatch(server: &Server, name: &str, args: &Map<String, Value>) -> Result<Value, McpError> {
    let text = |key: &str| {
        args.get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| McpError::new("param-missing", format!("`{key}` is required")))
    };
    match name {
        "workflow-list" => Ok(server.list()),
        "workflow-get" => server.get(text("name")?),
        "workflow-run" => server.run(args),
        "workflow-run-status" => server.status(text("run_id")?),
        "workflow-run-log" => server.log(
            text("run_id")?,
            args.get("offset").and_then(Value::as_u64).unwrap_or(0),
            args.get("limit")
                .and_then(Value::as_u64)
                .and_then(|l| usize::try_from(l).ok()),
        ),
        _ => Err(McpError::new("tool-unknown", format!("no tool `{name}`"))),
    }
}

fn reply(id: &Value, result: &Value) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string()
}

fn error_reply(id: &Value, code: i32, message: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }).to_string()
}

fn tool_list() -> Value {
    let caller = json!({ "type": "string", "description": "Who asks (free text, logged with a run, used for no right yet)." });
    let run_id =
        json!({ "type": "string", "description": "The id that workflow-run returned; opaque." });
    json!([
        { "name": "workflow-list", "description": "The workflows this server may start: name, description, params, writes.", "inputSchema": { "type": "object", "properties": { "caller": caller } } },
        { "name": "workflow-get", "description": "One workflow by name.", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" }, "caller": caller }, "required": ["name"] } },
        { "name": "workflow-run", "description": "Starts a workflow in the background and returns its run_id. dry_run defaults to true; a real run of a writing workflow needs after_dry_run: the run_id of a finished dry run with the same params.", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" }, "params": { "type": "object" }, "dry_run": { "type": "boolean" }, "after_dry_run": { "type": "string" }, "caller": caller }, "required": ["name"] } },
        { "name": "workflow-run-status", "description": "State of a run: running or exited, exit_code, started, ended.", "inputSchema": { "type": "object", "properties": { "run_id": run_id, "caller": caller }, "required": ["run_id"] } },
        { "name": "workflow-run-log", "description": "A chunk of the log of a run from offset, and the next offset.", "inputSchema": { "type": "object", "properties": { "run_id": run_id, "offset": { "type": "integer" }, "limit": { "type": "integer" }, "caller": caller }, "required": ["run_id"] } }
    ])
}
