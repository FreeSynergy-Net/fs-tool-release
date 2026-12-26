//! Pattern: Facade (the one place that knows where `git` is; the lists of the tool are read ONLY from `origin/main` after a fetch, never from a
//! working tree, and a fetch that fails is an error: there is no stale list).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The only remote URLs of the tool checkout that are trusted (N21): `origin/main` of any other remote is not the tool.
const TOOL_ORIGINS: [&str; 2] = [
    "https://github.com/FreeSynergy-Net/fs-tool-release",
    "https://github.com/FreeSynergy-Net/fs-tool-release.git",
];

/// The tool checkout whose `origin/main` holds the data lists.
#[derive(Clone, Debug)]
pub struct OriginReader {
    git: PathBuf,
    checkout: PathBuf,
    /// Extra origin URLs that count as the tool: tests only (the feature `test-double`); production has exactly [`TOOL_ORIGINS`].
    extra_origins: Vec<String>,
}

impl OriginReader {
    /// A reader for `checkout` with the `git` at the first of `git_paths` that is an absolute file (production passes its fixed list).
    ///
    /// # Errors
    /// No `git` at any of the listed paths.
    pub fn production(git_paths: &[&str], checkout: &Path) -> Result<Self, String> {
        let git = git_paths
            .iter()
            .map(Path::new)
            .find(|p| p.is_absolute() && p.is_file())
            .ok_or("no git at a listed path")?;
        Ok(Self {
            git: git.to_path_buf(),
            checkout: checkout.to_path_buf(),
            extra_origins: Vec::new(),
        })
    }

    /// Also trusts `url` as the origin of the tool checkout: tests only, where the origin is a folder.
    #[cfg(feature = "test-double")]
    #[must_use]
    pub fn allowing_origin(mut self, url: &str) -> Self {
        self.extra_origins.push(url.to_string());
        self
    }

    /// The `git` binary this reader runs (the same fixed path serves the history of the old index).
    #[must_use]
    pub fn git_path(&self) -> &Path {
        &self.git
    }

    /// The `origin` of the checkout must be the tool repo itself before anything read from `origin/main` is trusted.
    fn check_origin(&self) -> Result<(), String> {
        let url = self.run(&["remote", "get-url", "origin"])?;
        let url = url.trim();
        if TOOL_ORIGINS.contains(&url) || self.extra_origins.iter().any(|o| o == url) {
            Ok(())
        } else {
            Err(format!(
                "the origin {url:?} of the checkout is not the tool repo FreeSynergy-Net/fs-tool-release"
            ))
        }
    }

    fn run(&self, args: &[&str]) -> Result<String, String> {
        let out = Command::new(&self.git)
            .arg("-C")
            .arg(&self.checkout)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).into_owned())
        } else {
            Err(format!(
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }

    /// Fetch `origin main`; the lists are read after it and never when it failed.
    ///
    /// # Errors
    /// The origin is not the tool repo, or the fetch failed.
    pub fn refresh(&self) -> Result<Fresh<'_>, String> {
        self.check_origin()?;
        self.run(&["fetch", "--quiet", "origin", "main"])?;
        Ok(Fresh(self))
    }
}

/// An `origin/main` that was fetched just now from the checked origin: only this handle can read (the order refresh, then read is a type).
#[derive(Debug)]
pub struct Fresh<'a>(&'a OriginReader);

impl Fresh<'_> {
    /// The 40-hex commit of `origin/main` that was just fetched.
    ///
    /// # Errors
    /// `git rev-parse` fails.
    pub fn commit(&self) -> Result<String, String> {
        Ok(self
            .0
            .run(&["rev-parse", "refs/remotes/origin/main"])?
            .trim()
            .to_string())
    }

    /// The text of `path` (a plain repo path under `data/`) on `origin/main`.
    ///
    /// # Errors
    /// The path is not a plain `data/<name>` path, or the file is not on `origin/main`.
    pub fn read(&self, path: &str) -> Result<String, String> {
        let plain = path.strip_prefix("data/").is_some_and(|rest| {
            !rest.is_empty()
                && !rest.contains(['/', '\\'])
                && !rest.starts_with('.')
                && !rest.contains(char::is_whitespace)
        });
        if !plain {
            return Err(format!("{path:?} is not a plain data/<name> path"));
        }
        self.0
            .run(&["show", &format!("refs/remotes/origin/main:{path}")])
    }
}
