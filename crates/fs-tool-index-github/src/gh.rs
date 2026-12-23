//! Pattern: Facade (the one place that knows where `gh` is and how it is started; production mode runs only a `gh` at a listed absolute path).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Why `gh` cannot be used.
#[derive(Debug, PartialEq, Eq)]
pub enum GhRefusal {
    /// No `gh` at any of the listed absolute paths (production mode never searches `PATH`).
    NotFound,
}

/// The `gh` binary to run.
#[derive(Clone, Debug)]
pub struct Gh {
    path: PathBuf,
}

impl Gh {
    /// The `gh` at the first of `paths` that is a file. Production passes the fixed list of the build host.
    ///
    /// # Errors
    /// [`GhRefusal::NotFound`] when none of the paths holds a file.
    pub fn production(paths: &[&str]) -> Result<Self, GhRefusal> {
        paths
            .iter()
            .map(Path::new)
            .find(|p| p.is_absolute() && p.is_file())
            .map(|p| Self {
                path: p.to_path_buf(),
            })
            .ok_or(GhRefusal::NotFound)
    }

    /// A `gh` at an exact path (a test double; the test passes its own script, never a global one). Only with the `test-double` feature, which
    /// only the tests of this crate enable.
    #[cfg(feature = "test-double")]
    #[must_use]
    pub fn at(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
        }
    }

    /// A command for this `gh` with the given arguments; stdout and stderr are the caller's to set.
    #[must_use]
    pub fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(&self.path);
        command.args(args);
        command
    }
}

/// The part of stderr of `gh` kept in a failure message.
const STDERR_TAIL: usize = 1000;

/// The cleared environment of every `gh` child: only the token, and UTC as the zone (no `GH_HOST`, no `GH_REPO`, nothing that could point `gh` elsewhere).
pub(crate) fn clear_environment(command: &mut Command) {
    command.env_clear();
    command.env("TZ", "UTC");
    if let Some(token) = std::env::var_os("GH_TOKEN") {
        command.env("GH_TOKEN", token);
    }
}

/// Runs a prepared `gh` command in the cleared environment and returns its stdout; a failure carries a bounded tail of stderr for the run report.
pub(crate) fn run_cleared(mut command: Command, what: &str) -> Result<String, String> {
    clear_environment(&mut command);
    let out = command
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("gh could not start: {e}"))?;
    if !out.status.success() {
        let tail = &out.stderr[out.stderr.len().saturating_sub(STDERR_TAIL)..];
        return Err(format!(
            "{what} failed: {}: {}",
            out.status,
            String::from_utf8_lossy(tail).trim()
        ));
    }
    String::from_utf8(out.stdout).map_err(|_| "the output of gh is not UTF-8".into())
}
