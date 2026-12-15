//! Pattern: Strategy + port (does a file exist at a commit of another repo: one production kind that asks raw.githubusercontent.com through `curl`; tests use a fixture kind).
//!
//! `curl` is the smallest way: no HTTP crate in the dependency graph, and it is on the Ubuntu and Windows runners. Only the status line of a `HEAD` request is read.

use std::process::Command;

/// One file of a repo of the org at a full commit: the thing a `uses:` line of a workflow names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RemoteFile {
    /// The repo name inside the org (`fs-tool-release`).
    pub repo: String,
    /// The path inside the repo (`.github/workflows/_windows-check.yml`).
    pub path: String,
    /// The full commit SHA (40 hex digits).
    pub sha: String,
}

/// The answer of a [`RemoteFiles`] source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    /// The file is there.
    Present,
    /// The repo answered and has no such file at that commit.
    Absent,
    /// It could not be asked or the answer says nothing about the file (never read as "present" or "absent"); the reason as text.
    Unknown(String),
}

/// Strategy: where the existence of a file at a commit is asked.
pub trait RemoteFiles {
    /// Whether `file` exists.
    fn presence(&self, file: &RemoteFile) -> Presence;
}

/// `curl -sSI https://raw.githubusercontent.com/<org>/<repo>/<sha>/<path>` (read only, no credentials).
#[derive(Debug, Clone, Copy, Default)]
pub struct RawGithub;

/// The org whose callers are checked.
pub const ORG: &str = "FreeSynergy-Net";

impl RemoteFiles for RawGithub {
    fn presence(&self, f: &RemoteFile) -> Presence {
        let url = format!(
            "https://raw.githubusercontent.com/{ORG}/{}/{}/{}",
            f.repo, f.sha, f.path
        );
        let out = match Command::new("curl")
            .args(["-sS", "-I", "--max-time", "20", "--proto", "=https", "--"])
            .arg(&url)
            .output()
        {
            Ok(o) => o,
            Err(e) => return Presence::Unknown(format!("cannot run curl: {e}")),
        };
        if !out.status.success() {
            return Presence::Unknown(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        status_of(&String::from_utf8_lossy(&out.stdout))
    }
}

/// The answer for the headers of a `HEAD` response: 200 present, 404 absent, anything else unknown.
fn status_of(headers: &str) -> Presence {
    let code = headers
        .lines()
        .find(|l| l.starts_with("HTTP/"))
        .and_then(|l| l.split_whitespace().nth(1));
    match code {
        Some("200") => Presence::Present,
        Some("404") => Presence::Absent,
        Some(other) => Presence::Unknown(format!("HTTP status {other}")),
        None => Presence::Unknown("no HTTP status line in the answer".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_line_decides() {
        assert_eq!(status_of("HTTP/2 200 \r\nx: y\r\n"), Presence::Present);
        assert_eq!(status_of("HTTP/1.1 404 Not Found\r\n"), Presence::Absent);
        assert!(matches!(status_of("HTTP/2 503\r\n"), Presence::Unknown(_)));
        assert!(matches!(status_of(""), Presence::Unknown(_)));
    }
}
