//! Pattern: Facade (the one place that knows where `gh` is and how it is started; production mode runs only a `gh` at a listed absolute path).

use std::path::{Path, PathBuf};
use std::process::Command;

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
