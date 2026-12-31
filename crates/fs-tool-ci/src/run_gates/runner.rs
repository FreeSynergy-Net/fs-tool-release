//! Pattern: Chain of Responsibility (walks the steps in order; each runs or says why not) + Template Method (what `step()` of gates.sh does around every command).
//!
//! Per step: `gates-skip: <step>: <reason>` when it does not apply (R2); else the command runs with its whole output passed on, the output is kept in
//! `<work>/<step>.out` and its rc in `<work>/<step>.out.rc` (the report bridges read them as before), `gate <step>: rc=<rc>` is printed and a red
//! step becomes the finding `name|severity|rc|command`. A step that panics is red (rc 101) with its own finding (R1). The run never stops at a red step.

use std::fs;
use std::io::Write as _;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::time::Instant;

use super::execute::{execute, Execution, Outcome};
use super::step::{Applies, Step};
use super::subject::Subject;

/// The rc of a step whose own code panicked.
pub const PANICKED: i32 = 101;

/// One step that ran.
#[derive(Debug, Clone, PartialEq)]
pub struct StepRecord {
    pub name: String,
    pub rc: i32,
    pub seconds: f64,
    /// The sum of the nextest `Summary [ N s]` times in its output (the pure test run).
    pub nextest_seconds: Option<f64>,
}

/// What the walk collected.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Collected {
    pub records: Vec<StepRecord>,
    /// `name|severity|rc|command`, in the order the steps ran.
    pub findings: Vec<String>,
    /// `<step>: <reason>` of every skipped step.
    pub skips: Vec<String>,
}

/// The walker of one run.
pub struct Runner<'a> {
    pub execution: Execution<'a>,
    /// The folder of the step outputs (`finding_work` of gates.sh).
    pub work: &'a Path,
    pub collected: Collected,
}

/// The finding line of a red step.
#[must_use]
pub fn finding_line(name: &str, severity: &str, rc: i32, command: &str) -> String {
    format!("{name}|{severity}|{rc}|{command}")
}

/// The skip line (R2).
#[must_use]
pub fn skip_line(name: &str, reason: &str) -> String {
    format!("gates-skip: {name}: {reason}")
}

/// The sum of the nextest `Summary [ <seconds>s]` lines of an output, `None` without one (the awk of `step()`).
#[must_use]
pub fn nextest_seconds(output: &str) -> Option<f64> {
    let times: Vec<f64> = output
        .lines()
        .filter_map(|l| {
            let rest = l.trim_start_matches(' ').strip_prefix("Summary [")?;
            let (number, _) = rest.trim_start_matches(' ').split_once("s]")?;
            (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
                .then(|| number.parse().ok())?
        })
        .collect();
    (!times.is_empty()).then(|| times.iter().sum())
}

impl Runner<'_> {
    fn print(&self, line: &str) {
        if self.execution.echo {
            println!("{line}");
            let _ = std::io::stdout().flush();
        }
    }

    /// Runs every step of the list in order.
    pub fn walk(&mut self, steps: &[Box<dyn Step>], subject: &Subject) {
        for step in steps {
            self.one(step.as_ref(), subject);
        }
    }

    /// Runs one step (or records its skip).
    pub fn one(&mut self, step: &dyn Step, subject: &Subject) {
        let name = step.name().to_string();
        let decided = panic::catch_unwind(AssertUnwindSafe(|| step.applies(subject)));
        match decided {
            Ok(Applies::No(reason)) => {
                self.print(&skip_line(&name, &reason.text));
                self.collected
                    .skips
                    .push(format!("{name}: {}", reason.text));
                if reason.evidence {
                    let line = format!("gates-skipped: {name} ({})", reason.text);
                    self.print(&line);
                    let file = self.work.join("skipped.out");
                    let old = fs::read_to_string(&file).unwrap_or_default();
                    let _ = fs::write(&file, format!("{old}{line}\n"));
                }
            }
            Ok(Applies::Yes) => self.run_step(step, &name, subject),
            Err(_) => self.record(
                &name,
                &step.severity().to_string(),
                "(no command: deciding the step panicked)",
                &Outcome {
                    rc: PANICKED,
                    output: format!(
                        "gates FAILED: step {name}: deciding whether it applies panicked\n"
                    ),
                },
                0.0,
            ),
        }
    }

    fn run_step(&mut self, step: &dyn Step, name: &str, subject: &Subject) {
        let started = Instant::now();
        let ran = panic::catch_unwind(AssertUnwindSafe(|| {
            let spec = step.command(subject);
            let outcome = execute(name, &spec, &self.execution);
            (spec.display, outcome)
        }));
        let (display, outcome) = ran.unwrap_or_else(|_| {
            let text = format!("gates FAILED: step {name} panicked (no outcome)\n");
            self.print(text.trim_end());
            (
                "(no command: the step panicked)".to_string(),
                Outcome {
                    rc: PANICKED,
                    output: text,
                },
            )
        });
        let seconds = started.elapsed().as_secs_f64();
        self.record(
            name,
            &step.severity().to_string(),
            &display,
            &outcome,
            seconds,
        );
    }

    fn record(
        &mut self,
        name: &str,
        severity: &str,
        display: &str,
        outcome: &Outcome,
        seconds: f64,
    ) {
        let file = self.work.join(format!("{name}.out"));
        let _ = fs::write(&file, &outcome.output);
        let _ = fs::write(
            self.work.join(format!("{name}.out.rc")),
            format!("{}\n", outcome.rc),
        );
        self.print(&format!("gate {name}: rc={}", outcome.rc));
        self.collected.records.push(StepRecord {
            name: name.to_string(),
            rc: outcome.rc,
            seconds,
            nextest_seconds: nextest_seconds(&outcome.output),
        });
        if outcome.rc != 0 {
            self.collected
                .findings
                .push(finding_line(name, severity, outcome.rc, display));
        }
    }
}
