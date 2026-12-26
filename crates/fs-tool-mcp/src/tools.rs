//! The five tools: `workflow-list`, `workflow-get`, `workflow-run`, `workflow-run-status`, `workflow-run-log`. Each returns a JSON value or a refusal.
//! Every call may carry a `caller` (free text, logged with a run, used for no right yet).
//!
//! Pattern: Facade over the allow list and the run store.

use crate::allow_list::Workflow;
use crate::gate;
use crate::ids::now_seconds;
use crate::params::{check, fill};
use crate::runs::{Meta, Store, LOG_CHUNK_MAX};
use crate::McpError;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The server state: what may run, where runs live, how to start a supervisor.
#[derive(Clone, Debug)]
pub struct Server {
    /// The allowed workflows.
    pub workflows: Vec<Workflow>,
    /// The run store.
    pub store: Store,
    /// A folder whose programs are preferred over the search path.
    pub bin_dir: Option<PathBuf>,
    /// The program that supervises a run (this binary).
    pub supervisor: PathBuf,
}

impl Server {
    fn workflow(&self, name: &str) -> Result<&Workflow, McpError> {
        self.workflows
            .iter()
            .find(|w| w.name == name)
            .ok_or_else(|| McpError::new("workflow-unknown", format!("no workflow `{name}`")))
    }

    /// `workflow-list`.
    #[must_use]
    pub fn list(&self) -> Value {
        Value::Array(self.workflows.iter().map(describe).collect())
    }

    /// `workflow-get`.
    ///
    /// # Errors
    /// `workflow-unknown`.
    pub fn get(&self, name: &str) -> Result<Value, McpError> {
        Ok(describe(self.workflow(name)?))
    }

    /// `workflow-run`: starts a run in the background and returns its id at once.
    ///
    /// # Errors
    /// The refusals of the parameters, the gate and the lock; `run-start` when the supervisor cannot be started.
    pub fn run(&self, arguments: &Map<String, Value>) -> Result<Value, McpError> {
        let name = arguments
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| McpError::new("param-missing", "`name` is required"))?;
        let w = self.workflow(name)?;
        let given = match arguments.get("params") {
            None => Map::new(),
            Some(Value::Object(m)) => m.clone(),
            Some(_) => return Err(McpError::new("param-bad", "`params` must be an object")),
        };
        let values = check(w, &given)?;
        let dry = arguments.get("dry_run").map_or(Ok(true), |v| {
            v.as_bool()
                .ok_or_else(|| McpError::new("param-bad", "`dry_run` must be true or false"))
        })?;
        let after = arguments.get("after_dry_run").and_then(Value::as_str);
        let template = if dry && !w.dry_run.is_empty() {
            &w.dry_run
        } else if dry && w.writes {
            return Err(McpError::new(
                "no-dry-run",
                "this workflow has no dry-run command",
            ));
        } else {
            &w.run
        };
        if !dry {
            gate::pass(&self.store, w, &values, after)?;
        }
        let dry_command = dry && !w.dry_run.is_empty();
        let writing = w.writes && !dry_command;
        if writing {
            gate::take_lock(&self.store)?;
        }
        let mut argv = fill(template, &values);
        if let Some(program) = argv.first_mut() {
            let found = self
                .bin_dir
                .as_ref()
                .map(|dir| dir.join(&*program))
                .filter(|candidate| candidate.is_file());
            match found {
                Some(path) => *program = path.to_string_lossy().into_owned(),
                None if w.writes => {
                    if writing {
                        gate::release(&self.store);
                    }
                    return Err(McpError::new(
                        "program-missing",
                        "a writing workflow runs only a program from --bin-dir (no search path)",
                    ));
                }
                None => {}
            }
        }
        let caller = arguments.get("caller").and_then(Value::as_str).map(|c| {
            c.chars()
                .filter(|c| !c.is_control())
                .take(128)
                .collect::<String>()
        });
        let meta = Meta {
            workflow: w.name.clone(),
            params: values,
            dry_run: dry,
            argv,
            env: w.env.clone(),
            caller,
            started: now_seconds(),
            after: if dry { None } else { after.map(str::to_owned) },
            lock: writing.then(|| "write.lock".to_owned()),
        };
        let started = self
            .store
            .create(&meta)
            .and_then(|id| self.spawn(&id).map(|()| id));
        if started.is_err() && writing {
            gate::release(&self.store);
        }
        Ok(json!({ "run_id": started?, "state": "running", "dry_run": dry }))
    }

    fn spawn(&self, id: &str) -> Result<(), McpError> {
        let mut command = Command::new(&self.supervisor);
        command
            .arg("--supervise")
            .arg(self.store.dir(id)?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            command.process_group(0);
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|e| McpError::new("run-start", e.to_string()))
    }

    /// `workflow-run-status`.
    ///
    /// # Errors
    /// `run-id-bad`, `run-unknown`.
    pub fn status(&self, id: &str) -> Result<Value, McpError> {
        let meta = self.store.meta(id)?;
        let base = json!({ "run_id": id, "workflow": meta.workflow, "dry_run": meta.dry_run, "started": meta.started, "caller": meta.caller });
        let mut out = base.as_object().cloned().unwrap_or_default();
        match self.store.status(id) {
            Some(s) => {
                out.extend([
                    ("state".to_owned(), json!("exited")),
                    ("exit_code".to_owned(), json!(s.exit_code)),
                    ("ended".to_owned(), json!(s.ended)),
                    ("log_capped".to_owned(), json!(s.log_capped)),
                ]);
            }
            None if self.lost(id, meta.started) => {
                out.extend([
                    ("state".to_owned(), json!("exited")),
                    ("exit_code".to_owned(), Value::Null),
                    ("lost".to_owned(), json!(true)),
                ]);
            }
            None => {
                out.insert("state".to_owned(), json!("running"));
            }
        }
        Ok(Value::Object(out))
    }

    fn lost(&self, id: &str, started: u64) -> bool {
        let pid = self
            .store
            .dir(id)
            .ok()
            .and_then(|d| std::fs::read_to_string(d.join("pid")).ok())
            .and_then(|t| t.trim().parse::<u32>().ok());
        match pid {
            Some(pid) => !gate::alive(pid),
            None => now_seconds().saturating_sub(started) > 30,
        }
    }

    /// `workflow-run-log`.
    ///
    /// # Errors
    /// `run-id-bad`, `run-unknown`.
    pub fn log(&self, id: &str, offset: u64, limit: Option<usize>) -> Result<Value, McpError> {
        let (text, next) = self.store.log(id, offset, limit.unwrap_or(LOG_CHUNK_MAX))?;
        Ok(json!({ "text": text, "next_offset": next }))
    }
}

fn describe(w: &Workflow) -> Value {
    let params: Vec<Value> = w
        .params
        .iter()
        .map(|p| json!({ "name": p.name, "kind": format!("{:?}", p.kind).to_lowercase(), "values": p.values, "description": p.description }))
        .collect();
    json!({ "name": w.name, "description": w.description, "params": params, "writes": w.writes, "require_dry_run": w.writes && w.require_dry_run, "has_dry_run": !w.dry_run.is_empty() })
}
