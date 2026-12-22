//! Pattern: Strategy (how programs are run and how time passes; the real ones here, a virtual clock in the tests).

use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use fs_kernel_types::{Monotonic, SystemMonotonic};

/// One program call. Arguments are never joined into a shell line.
#[derive(Debug, Clone, Default)]
pub struct Cmd {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
}

/// What a program call returned.
#[derive(Debug, Clone, Default)]
pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The text without ANSI escape sequences (`ESC [ ... final byte`, e.g. colours): a caller that forces colour
/// (`CARGO_TERM_COLOR=always`, as the CI does) must not change what is compared or shown.
#[must_use]
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' && it.peek() == Some(&'[') {
            it.next();
            for d in it.by_ref() {
                if ('@'..='~').contains(&d) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl Out {
    /// True when the program exited with 0.
    #[must_use]
    pub fn ok(&self) -> bool {
        self.code == 0
    }

    /// First line that carries an error, else the first non-empty line of stderr, else of stdout.
    #[must_use]
    pub fn first_error(&self) -> String {
        let all = strip_ansi(&format!("{}\n{}", self.stderr, self.stdout));
        let lines = || all.lines().map(str::trim).filter(|l| !l.is_empty());
        let pick = lines().find(|l| {
            let low = l.to_lowercase();
            low.contains("error")
                || low.contains("failed")
                || low.contains("fatal")
                || low.contains("rejected")
        });
        pick.or_else(|| lines().next())
            .unwrap_or("no output")
            .to_string()
    }
}

/// Runs programs. The chain never starts a process any other way, so a test can steer all of it.
pub trait Runner {
    /// # Errors
    /// When the program cannot be started at all (not when it exits non-zero).
    fn run(&self, cmd: &Cmd) -> io::Result<Out>;
}

/// The real thing: `std::process`, with extra environment (the tests put a fake `gh` first in `PATH`).
#[derive(Debug, Clone, Default)]
pub struct SystemRunner {
    pub env: Vec<(String, String)>,
}

impl Runner for SystemRunner {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        let mut c = Command::new(&cmd.program);
        c.args(&cmd.args)
            .stdin(Stdio::null())
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GH_PROMPT_DISABLED", "1");
        if let Some(dir) = &cmd.cwd {
            c.current_dir(dir);
        }
        for (k, v) in self.env.iter().chain(cmd.env.iter()) {
            c.env(k, v);
        }
        let out = c.output()?;
        Ok(Out {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// Time as the chain sees it: the reading of the ONE monotonic clock of the family (`fs_kernel_types::Monotonic`: the time since it
/// started, never going back) and a wait. Only the wait is the tool's own seam.
///
/// Pattern: Strategy (a wait is replaceable: the real one sleeps, the fake one only moves its reading) over `Monotonic`.
pub trait Wait: Monotonic {
    /// Let `d` pass (the real wait sleeps; the fake one only moves its reading forward).
    fn sleep(&self, d: Duration);
}

/// Real time: the monotonic clock of the machine, and a thread sleep.
#[derive(Clone, Copy, Debug)]
pub struct SystemWait(SystemMonotonic);

impl SystemWait {
    #[must_use]
    pub fn new() -> SystemWait {
        SystemWait(SystemMonotonic::start())
    }
}

impl Default for SystemWait {
    fn default() -> SystemWait {
        SystemWait::new()
    }
}

impl Monotonic for SystemWait {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
}

impl Wait for SystemWait {
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// Virtual time for tests: `sleep` only moves the reading forward and remembers how long it was asked to wait.
#[derive(Debug, Default)]
pub struct FakeWait {
    now: Mutex<Duration>,
    slept: Mutex<Duration>,
}

impl FakeWait {
    /// Total time the chain asked to wait.
    #[must_use]
    pub fn slept(&self) -> Duration {
        *self.slept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Monotonic for FakeWait {
    fn elapsed(&self) -> Duration {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Wait for FakeWait {
    fn sleep(&self, d: Duration) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) += d;
        *self.slept.lock().unwrap_or_else(PoisonError::into_inner) += d;
    }
}
