//! The run store: one folder per run under the run folder, with `meta.json` (what was started, by whom), `status.json` (written by the supervisor when the
//! command ended) and `log` (stdout and stderr of the command, size-capped). The folder is private to the user (mode 0700). The server holds no run in memory:
//! a run goes on after the client has gone, and any later server reads the same files.
//!
//! Pattern: Repository (files as the store).

use crate::ids::{is_run_id, new_run_id, now_seconds};
use crate::McpError;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// The most bytes one log may hold; the supervisor stops a command that writes more.
pub const LOG_CAP: u64 = 4 * 1024 * 1024;
/// The most bytes `workflow-run-log` returns in one call.
pub const LOG_CHUNK_MAX: usize = 64 * 1024;

/// What was started.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    /// The workflow.
    pub workflow: String,
    /// The checked parameters, in the declared order.
    pub params: Vec<(String, String)>,
    /// `true`: the dry-run command.
    pub dry_run: bool,
    /// The full argv.
    pub argv: Vec<String>,
    /// The environment variable names passed on.
    pub env: Vec<String>,
    /// Who asked (free text from the caller, logged, never used for a right).
    pub caller: Option<String>,
    /// When it was started (seconds since 1970).
    pub started: u64,
    /// The run that this real run follows (the dry run), if the gate was used.
    pub after: Option<String>,
    /// The lock file of a writing run (removed when it ended).
    pub lock: Option<String>,
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// The exit code, `None` when the command was killed or could not start.
    pub exit_code: Option<i32>,
    /// When it ended.
    pub ended: u64,
    /// The log reached the cap and the command was stopped.
    pub log_capped: bool,
}

/// The run store of one run folder.
#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Opens (and makes) the run folder; refuses a folder under `/tmp`.
    ///
    /// # Errors
    /// `run-dir-bad`.
    pub fn open(root: &Path) -> Result<Self, McpError> {
        let bad = |why: String| McpError::new("run-dir-bad", why);
        if root.starts_with("/tmp") {
            return Err(bad("the run folder must not be under /tmp".to_owned()));
        }
        fs::create_dir_all(root).map_err(|e| bad(e.to_string()))?;
        private(root).map_err(|e| bad(e.to_string()))?;
        Ok(Self {
            root: root.to_path_buf(),
        })
    }

    /// The folder of a run.
    ///
    /// # Errors
    /// `run-id-bad` for text that is no run id.
    pub fn dir(&self, id: &str) -> Result<PathBuf, McpError> {
        if is_run_id(id) {
            Ok(self.root.join(id))
        } else {
            Err(McpError::new("run-id-bad", "not a run id"))
        }
    }

    /// The folder for the write lock.
    #[must_use]
    pub fn lock_path(&self) -> PathBuf {
        self.root.join("write.lock")
    }

    /// Makes the folder of a new run and writes its meta.
    ///
    /// # Errors
    /// `run-store`.
    pub fn create(&self, meta: &Meta) -> Result<String, McpError> {
        let id = new_run_id();
        let dir = self.dir(&id)?;
        let io = |e: std::io::Error| McpError::new("run-store", e.to_string());
        fs::create_dir(&dir).map_err(io)?;
        private(&dir).map_err(io)?;
        let text =
            serde_json::to_string(meta).map_err(|e| McpError::new("run-store", e.to_string()))?;
        fs::write(dir.join("meta.json"), text).map_err(io)?;
        Ok(id)
    }

    /// The meta of a run.
    ///
    /// # Errors
    /// `run-unknown`.
    pub fn meta(&self, id: &str) -> Result<Meta, McpError> {
        read_json(&self.dir(id)?.join("meta.json"))
    }

    /// How the run ended, `None` while it runs.
    #[must_use]
    pub fn status(&self, id: &str) -> Option<Status> {
        read_json(&self.dir(id).ok()?.join("status.json")).ok()
    }

    /// A chunk of the log from `offset`, at most `limit` (and [`LOG_CHUNK_MAX`]) bytes, and the next offset.
    ///
    /// # Errors
    /// `run-unknown`.
    pub fn log(&self, id: &str, offset: u64, limit: usize) -> Result<(String, u64), McpError> {
        let bytes =
            fs::read(self.dir(id)?.join("log")).or_else(|_| self.meta(id).map(|_| Vec::new()))?;
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        let end = start
            .saturating_add(limit.min(LOG_CHUNK_MAX))
            .min(bytes.len());
        Ok((
            String::from_utf8_lossy(&bytes[start..end]).into_owned(),
            end as u64,
        ))
    }

    /// The seconds since the run ended, `None` while it runs.
    #[must_use]
    pub fn age_since_end(&self, id: &str) -> Option<u64> {
        self.status(id)
            .map(|s| now_seconds().saturating_sub(s.ended))
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, McpError> {
    let text = fs::read_to_string(path).map_err(|_| McpError::new("run-unknown", "no such run"))?;
    serde_json::from_str(&text)
        .map_err(|_| McpError::new("run-unknown", "the run files are damaged"))
}

#[cfg(unix)]
fn private(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

// The same signature as the unix version, which can fail.
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn private(_path: &Path) -> std::io::Result<()> {
    Ok(())
}
