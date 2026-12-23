//! Pattern: Adapter (the download of one release asset: streamed with a hard cap, hashed ONCE, written to a private file that the attestation
//! check then reads; there is no second download and no digest that comes from anywhere else).

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use fs_tool_index_generator::{sha256_hex, CrateFiles};

use crate::capped::copy_capped;
use crate::gh::Gh;

/// The ceiling of a `.crate` download, Cargo's own limit (a floor in code, never weaker).
pub const MAX_CRATE_BYTES: u64 = 10 * 1024 * 1024;

/// The time limit of one download: a slow drip must not hold the run (N1).
pub const FETCH_TIME_LIMIT: Duration = Duration::from_secs(120);

/// One downloaded asset.
#[derive(Debug, PartialEq, Eq)]
pub struct Downloaded {
    /// The private file (mode 0600 on Unix) holding exactly the hashed bytes.
    pub path: PathBuf,
    /// Lower-case hex sha256 of exactly those bytes.
    pub sha256: String,
    /// Size in bytes.
    pub size: u64,
}

/// Downloads assets with `gh api` into one scratch folder.
#[derive(Debug)]
pub struct GhDownloader {
    gh: Gh,
    scratch: PathBuf,
    cap: u64,
    limit: Duration,
}

impl GhDownloader {
    /// A downloader writing into `scratch` (our own scratch folder, never `/tmp`); the cap is [`MAX_CRATE_BYTES`].
    #[must_use]
    pub fn new(gh: Gh, scratch: &Path) -> Self {
        Self {
            gh,
            scratch: scratch.to_path_buf(),
            cap: MAX_CRATE_BYTES,
            limit: FETCH_TIME_LIMIT,
        }
    }

    /// The same with another (shorter) time limit; a longer one than [`FETCH_TIME_LIMIT`] is cut down to it.
    #[must_use]
    pub fn with_time_limit(mut self, limit: Duration) -> Self {
        self.limit = limit.min(FETCH_TIME_LIMIT);
        self
    }

    /// The same with another (lower) cap; a higher one than [`MAX_CRATE_BYTES`] is cut down to it.
    #[must_use]
    pub fn with_cap(mut self, cap: u64) -> Self {
        self.cap = cap.min(MAX_CRATE_BYTES);
        self
    }

    /// Download the asset behind the `gh api` path `api_path` as `file_name` (the name only; no folder part is allowed).
    ///
    /// # Errors
    /// The name has a folder part, `gh` cannot start or exits with a failure, the stream is over the cap (the child is killed at once), or the
    /// file cannot be written.
    pub fn fetch(&self, api_path: &str, file_name: &str) -> Result<Downloaded, String> {
        if file_name.is_empty() || file_name.contains(['/', '\\']) || file_name == ".." {
            return Err("the file name must be a plain name".into());
        }
        check_api_path(api_path)?;
        check_scratch(&self.scratch)?;
        let path = self.scratch.join(file_name);
        let mut file = private_file(&path)?;
        let mut command =
            self.gh
                .command(&["api", "-H", "Accept: application/octet-stream", api_path]);
        // the same cleared environment as every other `gh` call: only the token and TZ=UTC, no GH_HOST, no GH_REPO
        crate::gh::clear_environment(&mut command);
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("gh could not start: {e}"))?;
        let mut out = child.stdout.take().ok_or("no stdout of gh")?;
        let child = Arc::new(Mutex::new(child));
        // the watchdog kills the child when the time is up: the blocked read then sees the end of the pipe
        let (done, waiting) = mpsc::channel::<()>();
        let watched = Arc::clone(&child);
        let limit = self.limit;
        let timed_out = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&timed_out);
        let watchdog = std::thread::spawn(move || {
            if waiting.recv_timeout(limit).is_err() {
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
                let _ = watched.lock().map(|mut c| c.kill());
            }
        });
        let copied = copy_capped(&mut out, &mut file, self.cap);
        if copied.is_err() {
            let _ = child.lock().map(|mut c| c.kill());
        }
        let _ = done.send(());
        let _ = watchdog.join();
        let status = child
            .lock()
            .map_err(|_| "gh: lock".to_string())?
            .wait()
            .map_err(|e| format!("gh: {e}"))?;
        if timed_out.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = std::fs::remove_file(&path);
            return Err(format!(
                "gh was killed: more than {:?} for one download",
                self.limit
            ));
        }
        let copied = copied.inspect_err(|_| {
            let _ = std::fs::remove_file(&path);
        })?;
        if !status.success() {
            let _ = std::fs::remove_file(&path);
            return Err(format!("gh failed: {status}"));
        }
        Ok(Downloaded {
            path,
            sha256: copied.sha256,
            size: copied.size,
        })
    }
}

/// The `gh api` path of an asset: only a path of our own org, never an option, a full URL or a way up.
pub(crate) fn check_api_path(api_path: &str) -> Result<(), String> {
    let ok = (api_path.starts_with("repos/FreeSynergy-Net/")
        || api_path.starts_with("orgs/FreeSynergy-Net/repos?"))
        && !api_path
            .split('/')
            .any(|part| part == ".." || part.starts_with("..?"))
        && !api_path.contains(char::is_whitespace)
        && !api_path.contains("://")
        && !api_path.contains('%')
        && !api_path.contains('#');
    if ok {
        Ok(())
    } else {
        Err(format!(
            "the api path {api_path:?} is not a path of repos/FreeSynergy-Net/ or the org listing"
        ))
    }
}

/// Is this `FreeSynergy-Net/<name>` with exactly one slash and a plain name (letters, digits, `.`, `_`, `-`; never `.` or `..`)?
pub(crate) fn valid_slug(slug: &str) -> bool {
    slug.strip_prefix("FreeSynergy-Net/").is_some_and(|name| {
        !name.is_empty()
            && name != "."
            && name != ".."
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    })
}

/// The scratch folder must be ours alone: a folder others can enter lets them swap the file between the download and the check (N3).
/// The check reads the Unix mode bits, so it runs on Unix only; on Windows the folder must be made private by the ACL of its parent (no
/// check is made there).
fn check_scratch(dir: &Path) -> Result<(), String> {
    let meta = std::fs::metadata(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if !meta.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(format!(
                "{} must be private (0700): group or others have access",
                dir.display()
            ));
        }
    }
    Ok(())
}

/// A new file for the owner only; an existing file is never reused.
fn private_file(path: &Path) -> Result<std::fs::File, String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The downloads of one run by `(name, version)`. As [`CrateFiles`] it hands the generator the bytes of the private file, and only when they still hash
/// to the digest taken while streaming (the file is the same, never a later copy).
#[derive(Debug, Default)]
pub struct Downloads(pub std::collections::BTreeMap<(String, String), Downloaded>);

impl CrateFiles for Downloads {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        let d = self.0.get(&(name.to_string(), version.to_string()))?;
        let bytes = std::fs::read(&d.path).ok()?;
        (sha256_hex(&bytes) == d.sha256).then_some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::check_api_path;

    #[test]
    fn k1_03_a_fragment_in_an_api_path_is_refused() {
        assert!(check_api_path("repos/FreeSynergy-Net/fs-lib-a/git/ref/tags/v1.0.0#x").is_err());
        assert!(check_api_path("repos/FreeSynergy-Net/fs-lib-a/git/ref/tags/v1.0.0").is_ok());
    }
}
