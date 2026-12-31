//! Pattern: Command (runs the command of one step: stdout and stderr merged into one stream that is passed on whole and kept, the rc of the command itself).
//!
//! Fail closed (R1): a program that cannot start (127 not found, 126 otherwise), a bridge without bash (127), a step past its time (124, killed) and a
//! process killed by a signal (128 + signal, as bash reports it) are all red; none of them is ever 0.

use std::io::{self, Read as _, Write as _};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use super::environment::Environment;
use super::step::{Action, CommandSpec};

/// What one step left: its rc and its whole output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub rc: i32,
    pub output: String,
}

/// Everything a step runs in.
pub struct Execution<'a> {
    pub root: &'a Path,
    pub environment: &'a Environment,
    /// Library mode: `--locked` is dropped from plain cargo calls.
    pub library: bool,
    pub timeout: Duration,
    /// Pass the output on to stdout while it runs (the tee of `step()`).
    pub echo: bool,
}

/// The rc when the step ran past its time (as timeout(1)).
pub const TIMED_OUT: i32 = 124;

fn say(context: &Execution<'_>, text: &str) -> String {
    let line = format!("{text}\n");
    if context.echo {
        print!("{line}");
        let _ = io::stdout().flush();
    }
    line
}

fn rc_of(status: ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    1
}

/// Runs the command of the step `name` and returns its outcome; never panics on a failing process.
#[must_use]
pub fn execute(name: &str, spec: &CommandSpec, context: &Execution<'_>) -> Outcome {
    match &spec.action {
        Action::Fail { text } => Outcome {
            rc: 1,
            output: say(context, text),
        },
        Action::Process {
            program,
            arguments,
            environment,
            drop_locked,
        } => {
            if let Some(bridge) = spec.bridge {
                if program == "bash" && context.environment.find_program("bash").is_none() {
                    let text = format!("gates FAILED: step {name} is a bridge ({bridge} in data/run-gates-bridges.toml) and needs bash, which was not found");
                    return Outcome {
                        rc: 127,
                        output: say(context, &text),
                    };
                }
            }
            let arguments: Vec<&String> = arguments
                .iter()
                .filter(|a| !(*drop_locked && context.library && *a == "--locked"))
                .collect();
            run_process(name, program, &arguments, environment, context)
        }
    }
}

fn run_process(
    name: &str,
    program: &str,
    arguments: &[&String],
    extra: &[(String, String)],
    context: &Execution<'_>,
) -> Outcome {
    let started = (|| -> io::Result<_> {
        let (reader, writer) = io::pipe()?;
        let mut command = Command::new(program);
        command
            .args(arguments)
            .current_dir(context.root)
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer);
        context.environment.apply(&mut command);
        for (k, v) in extra {
            command.env(k, v);
        }
        let child = command.spawn();
        drop(command);
        Ok((child?, reader))
    })();
    let (mut child, mut reader) = match started {
        Ok(pair) => pair,
        Err(e) => {
            let rc = if e.kind() == io::ErrorKind::NotFound {
                127
            } else {
                126
            };
            let text = format!("gates FAILED: step {name} could not start {program}: {e}");
            return Outcome {
                rc,
                output: say(context, &text),
            };
        }
    };
    let echo = context.echo;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut all = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => {
                    if echo {
                        let mut out = io::stdout().lock();
                        let _ = out.write_all(&buffer[..n]);
                        let _ = out.flush();
                    }
                    all.extend_from_slice(&buffer[..n]);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = sender.send(all);
    });
    let deadline = Instant::now() + context.timeout;
    let mut note = None;
    let rc = loop {
        match child.try_wait() {
            Ok(Some(status)) => break rc_of(status),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                note = Some(format!(
                    "gates FAILED: step {name} ran longer than {} s and was stopped",
                    context.timeout.as_secs()
                ));
                break TIMED_OUT;
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(e) => {
                let _ = child.kill();
                note = Some(format!("gates FAILED: step {name}: no outcome ({e})"));
                break 1;
            }
        }
    };
    // A process that was stopped may leave a child behind that still holds the pipe: wait a little, never forever.
    let bytes = if note.is_some() {
        receiver
            .recv_timeout(Duration::from_secs(10))
            .unwrap_or_default()
    } else {
        receiver.recv().unwrap_or_default()
    };
    let mut output = String::from_utf8_lossy(&bytes).into_owned();
    if let Some(text) = note {
        output.push_str(&say(context, &text));
    }
    Outcome { rc, output }
}
