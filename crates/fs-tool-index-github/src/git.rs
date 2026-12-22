//! Pattern: Facade (the one place that knows where `git` is; the lists of the tool are read ONLY from `origin/main` after a fetch, never from a
//! working tree, and a fetch that fails is an error: there is no stale list).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The tool checkout whose `origin/main` holds the data lists.
#[derive(Clone, Debug)]
pub struct OriginReader {
    git: PathBuf,
    checkout: PathBuf,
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
        })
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
    /// The fetch failed.
    pub fn refresh(&self) -> Result<(), String> {
        self.run(&["fetch", "--quiet", "origin", "main"])
            .map(|_| ())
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
        self.run(&["show", &format!("refs/remotes/origin/main:{path}")])
    }
}
