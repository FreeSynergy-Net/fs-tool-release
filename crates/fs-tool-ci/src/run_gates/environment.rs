//! Pattern: Value Object (the environment gates.sh exports for its steps: set and removed variables, the PATH lookup of `command -v`).

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The environment every process of the run gets on top of the inherited one.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    set: BTreeMap<String, String>,
    unset: Vec<String>,
}

/// What a short fact command returned.
#[derive(Debug, Clone)]
pub struct Captured {
    /// `None`: the program could not be started.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Captured {
    /// True when the program ran and exited 0.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }
}

impl Environment {
    /// Sets a variable for every process.
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.unset.retain(|k| k != key);
        self.set.insert(key.into(), value.into());
    }

    /// Removes a variable for every process (`unset` in gates.sh).
    pub fn unset(&mut self, key: &str) {
        self.set.remove(key);
        self.unset.push(key.into());
    }

    /// The value a process sees: set here, else inherited unless removed.
    #[must_use]
    pub fn value(&self, key: &str) -> Option<String> {
        if let Some(v) = self.set.get(key) {
            return Some(v.clone());
        }
        if self.unset.iter().any(|k| k == key) {
            return None;
        }
        env::var(key).ok()
    }

    /// The value, empty counts as not set (`${X:-}` tests of gates.sh).
    #[must_use]
    pub fn non_empty(&self, key: &str) -> Option<String> {
        self.value(key).filter(|v| !v.is_empty())
    }

    /// Puts the environment on a command.
    pub fn apply(&self, command: &mut Command) {
        for k in &self.unset {
            command.env_remove(k);
        }
        for (k, v) in &self.set {
            command.env(k, v);
        }
    }

    /// `command -v <name>` over the PATH a process sees.
    #[must_use]
    pub fn find_program(&self, name: &str) -> Option<PathBuf> {
        let path = self.value("PATH")?;
        let names = if cfg!(windows) {
            vec![format!("{name}.exe"), name.to_string()]
        } else {
            vec![name.to_string()]
        };
        env::split_paths(&path)
            .flat_map(|d| names.iter().map(move |n| d.join(n)))
            .find(|p| is_program(p))
    }

    /// Runs a short fact command (output captured, no stdin) in `cwd`.
    #[must_use]
    pub fn capture(&self, program: &str, arguments: &[&str], cwd: &Path) -> Captured {
        let mut command = Command::new(program);
        command
            .args(arguments)
            .current_dir(cwd)
            .stdin(Stdio::null());
        self.apply(&mut command);
        match command.output() {
            Ok(out) => Captured {
                code: Some(out.status.code().unwrap_or(1)),
                stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            },
            Err(e) => Captured {
                code: None,
                stdout: String::new(),
                stderr: format!("cannot start {program}: {e}"),
            },
        }
    }
}

/// A file that may be run (on Unix: an execute bit).
#[must_use]
pub fn is_program(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}
