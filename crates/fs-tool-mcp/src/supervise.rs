//! The supervisor: the server starts itself as `fs-tool-mcp --supervise <run folder>` for every run, so the run goes on and its end is written down even
//! when the client (and the server it talked to) is gone. It runs the command with a cleared environment (only the names the workflow lists), the log
//! as stdout and stderr, and stops a command whose log passes the cap. The command runs in a process group of its own and the whole group is killed at the
//! cap and when the command ends, so a grandchild (`git`, `gh`) cannot outlive the run or go on writing the log. The cap is read every 100 ms, so a log can
//! pass it by what the command writes in that time.
//!
//! Pattern: Supervisor process.

use crate::gate;
use crate::ids::now_seconds;
use crate::runs::{Meta, Status, Store, LOG_CAP};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Runs the command of the run folder to its end and writes `status.json`; returns the exit code of the supervisor itself (0 when it did its job).
#[must_use]
pub fn supervise(run_dir: &Path) -> i32 {
    let Ok(text) = fs::read_to_string(run_dir.join("meta.json")) else {
        return 2;
    };
    let Ok(meta) = serde_json::from_str::<Meta>(&text) else {
        return 2;
    };
    let _ = fs::write(run_dir.join("pid"), std::process::id().to_string());
    let store = run_dir.parent().and_then(|root| Store::open(root).ok());
    if let (Some(store), Some(_)) = (&store, &meta.lock) {
        gate::lock_owner(store, std::process::id());
    }
    let status = run(run_dir, &meta);
    if let Ok(text) = serde_json::to_string(&status) {
        let tmp = run_dir.join("status.tmp");
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(&tmp, run_dir.join("status.json"));
        }
    }
    if let (Some(store), Some(_)) = (&store, &meta.lock) {
        gate::release(store);
    }
    0
}

fn run(run_dir: &Path, meta: &Meta) -> Status {
    let ended = |exit_code, log_capped| Status {
        exit_code,
        ended: now_seconds(),
        log_capped,
    };
    let Some((program, args)) = meta.argv.split_first() else {
        return ended(None, false);
    };
    let Ok(log) = fs::File::create(run_dir.join("log")) else {
        return ended(None, false);
    };
    let Ok(log_err) = log.try_clone() else {
        return ended(None, false);
    };
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(log_err);
    for name in &meta.env {
        if let Ok(value) = std::env::var(name) {
            command.env(name, value);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let Ok(mut child) = command.spawn() else {
        return ended(None, false);
    };
    let group = child.id();
    loop {
        match child.try_wait() {
            Ok(Some(code)) => {
                kill_group(group);
                return ended(code.code(), false);
            }
            Ok(None) => {}
            Err(_) => return ended(None, false),
        }
        if fs::metadata(run_dir.join("log")).is_ok_and(|m| m.len() > LOG_CAP) {
            kill_group(group);
            let _ = child.kill();
            let _ = child.wait();
            return ended(None, true);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Kills every process of the group of the command (the group id is the id of the command). Nothing to do when the group is already gone.
#[cfg(unix)]
fn kill_group(group: u32) {
    let program = ["/usr/bin/kill", "/bin/kill"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
        .unwrap_or("kill");
    let _ = Command::new(program)
        .args(["-KILL", "--", &format!("-{group}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_group(_group: u32) {}
