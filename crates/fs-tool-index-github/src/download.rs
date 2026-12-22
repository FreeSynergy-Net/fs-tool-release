//! Pattern: Adapter (the download of one release asset: streamed with a hard cap, hashed ONCE, written to a private file that the attestation
//! check then reads; there is no second download and no digest that comes from anywhere else).

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use fs_tool_index_generator::{sha256_hex, CrateFiles};

use crate::capped::copy_capped;
use crate::gh::Gh;

/// The ceiling of a `.crate` download, Cargo's own limit (a floor in code, never weaker).
pub const MAX_CRATE_BYTES: u64 = 10 * 1024 * 1024;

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
}

impl GhDownloader {
    /// A downloader writing into `scratch` (our own scratch folder, never `/tmp`); the cap is [`MAX_CRATE_BYTES`].
    #[must_use]
    pub fn new(gh: Gh, scratch: &Path) -> Self {
        Self {
            gh,
            scratch: scratch.to_path_buf(),
            cap: MAX_CRATE_BYTES,
        }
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
        let path = self.scratch.join(file_name);
        let mut file = private_file(&path)?;
        let mut child = self
            .gh
            .command(&["api", "-H", "Accept: application/octet-stream", api_path])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("gh could not start: {e}"))?;
        let mut out = child.stdout.take().ok_or("no stdout of gh")?;
        let copied = copy_capped(&mut out, &mut file, self.cap);
        if copied.is_err() {
            let _ = child.kill();
        }
        let status = child.wait().map_err(|e| format!("gh: {e}"))?;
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
fn check_api_path(api_path: &str) -> Result<(), String> {
    let ok = api_path.starts_with("repos/FreeSynergy-Net/")
        && !api_path.contains("..")
        && !api_path.contains(char::is_whitespace)
        && !api_path.contains("://");
    if ok {
        Ok(())
    } else {
        Err(format!(
            "the api path {api_path:?} is not a path of repos/FreeSynergy-Net/"
        ))
    }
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
