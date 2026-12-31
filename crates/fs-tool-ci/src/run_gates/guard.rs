//! Pattern: Guard (the lock `.gates.lock` and the tree snapshots of `lib_gates_guard.sh`: the lock and the sweeps ported, the snapshot itself bridged).
//!
//! The lock holds the PID of the running gate; a second run in the same worktree stops. A lock of a dead PID, or of a live PID that is no gate run
//! (`/proc/<pid>/cmdline` without `gates.sh` or `run-gates`), is replaced. The lock is removed when the run ends, only when it is ours.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::environment::Environment;

pub const LOCK_NAME: &str = ".gates.lock";

/// True when a process with this PID exists (`kill -0`).
#[must_use]
pub fn alive(pid: &str) -> bool {
    if pid.is_empty() || !pid.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    if Path::new("/proc/self").exists() {
        return Path::new("/proc").join(pid).exists();
    }
    Command::new("kill")
        .args(["-0", pid])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn is_gate_run(pid: &str) -> bool {
    match fs::read(Path::new("/proc").join(pid).join("cmdline")) {
        Ok(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            text.contains("gates.sh") || text.contains("run-gates")
        }
        Err(_) => true,
    }
}

/// The held lock; dropping it removes the file when it still holds our PID.
#[derive(Debug)]
pub struct Lock {
    path: PathBuf,
    pid: String,
}

impl Lock {
    /// Takes `<root>/.gates.lock`.
    ///
    /// # Errors
    /// The text when another gate run lives in this worktree or the file cannot be made.
    pub fn take(root: &Path) -> Result<Lock, String> {
        let path = root.join(LOCK_NAME);
        let pid = std::process::id().to_string();
        for _ in 0..2 {
            if let Ok(mut file) = OpenOptions::new().write(true).create_new(true).open(&path) {
                let _ = writeln!(file, "{pid}");
                return Ok(Lock { path, pid });
            }
            let holder = fs::read_to_string(&path)
                .unwrap_or_default()
                .trim()
                .to_string();
            if !holder.is_empty() && holder != pid && alive(&holder) && is_gate_run(&holder) {
                return Err(format!(
                    "gates FAILED: a gate run is already running in {} (PID {holder}, {})",
                    root.display(),
                    path.display()
                ));
            }
            let _ = fs::remove_file(&path);
        }
        Err(format!("gates FAILED: cannot take {}", path.display()))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if fs::read_to_string(&self.path).is_ok_and(|t| t.trim() == self.pid) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// `<git dir>/gates-guard`, made when missing.
///
/// # Errors
/// When git cannot name the git dir or the folder cannot be made.
pub fn snapshot_folder(environment: &Environment, root: &Path) -> Result<PathBuf, String> {
    let out = environment.capture("git", &["rev-parse", "--absolute-git-dir"], root);
    if !out.ok() {
        return Err(format!(
            "gates FAILED: git rev-parse --absolute-git-dir in {}: {}",
            root.display(),
            out.stderr.trim()
        ));
    }
    let folder = PathBuf::from(out.stdout.trim()).join("gates-guard");
    fs::create_dir_all(&folder).map_err(|e| format!("gates FAILED: {}: {e}", folder.display()))?;
    Ok(folder)
}

/// Removes the entries `<prefix><pid>[<anything>]` of dead PIDs in `folder` (snapshots `snap.<pid>[.end]`, run folders `gates-run.<pid>.<x>`).
pub fn sweep(folder: &Path, prefix: &str) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(rest) = name.strip_prefix(prefix) else {
            continue;
        };
        let pid: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if pid.is_empty() || alive(&pid) {
            continue;
        }
        let path = entry.path();
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        if removed.is_err() {
            eprintln!("gates: warning: could not remove {}", path.display());
        }
    }
}

/// The snapshot of the working tree into `out` (bridge `guard-snapshot`: `gates_guard_snapshot` of `lib_gates_guard.sh`).
///
/// # Errors
/// When the bridge could not run.
pub fn snapshot(
    environment: &Environment,
    scripts: &Path,
    root: &Path,
    out: &Path,
) -> Result<(), String> {
    let library = scripts.join("lib_gates_guard.sh");
    let (library, root_text, out_text) = (
        library.display().to_string(),
        root.display().to_string(),
        out.display().to_string(),
    );
    let ran = environment.capture(
        "bash",
        &[
            "-c",
            "set -uo pipefail; . \"$0\"; gates_guard_snapshot \"$@\"",
            &library,
            &root_text,
            &out_text,
        ],
        root,
    );
    if ran.code.is_none() {
        return Err(format!(
            "gates FAILED: the guard snapshot needs bash (bridge guard-snapshot): {}",
            ran.stderr.trim()
        ));
    }
    Ok(())
}

/// True when two snapshot files are byte-equal (`cmp -s`); a missing file is never equal.
#[must_use]
pub fn same(a: &Path, b: &Path) -> bool {
    matches!((fs::read(a), fs::read(b)), (Ok(x), Ok(y)) if x == y)
}
