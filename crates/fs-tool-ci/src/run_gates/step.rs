//! Pattern: Command (one gate step: name, severity, the decision whether it applies, the command it runs) + Strategy (`applies` per step).

use std::fmt;
use std::path::Path;

use super::subject::Subject;

/// The severity column of a finding line (`name|severity|rc|command`), the same four words as `step()` of gates.sh.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Style,
    Lint,
    Rule,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "error",
            Severity::Style => "style",
            Severity::Lint => "lint",
            Severity::Rule => "rule",
        })
    }
}

/// Why a step does not run. `evidence`: gates.sh writes a `gates-skipped: <step> (<reason>)` line for it that the evidence block reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    pub text: String,
    pub evidence: bool,
}

/// The decision of one step for one subject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applies {
    Yes,
    No(Reason),
}

impl Applies {
    /// A skip without an evidence line.
    #[must_use]
    pub fn no(text: impl Into<String>) -> Applies {
        Applies::No(Reason {
            text: text.into(),
            evidence: false,
        })
    }

    /// A skip that also goes into the evidence block as "not run here".
    #[must_use]
    pub fn not_run(text: impl Into<String>) -> Applies {
        Applies::No(Reason {
            text: text.into(),
            evidence: true,
        })
    }

    /// `Yes` when the condition holds, else a skip with the reason.
    #[must_use]
    pub fn when(condition: bool, reason: &str) -> Applies {
        if condition {
            Applies::Yes
        } else {
            Applies::no(reason)
        }
    }
}

/// What the runner does for a step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Start a program. `drop_locked`: in library mode `--locked` is taken out (the `cargo()` wrapper of gates.sh, plain cargo calls only).
    Process {
        program: String,
        arguments: Vec<String>,
        environment: Vec<(String, String)>,
        drop_locked: bool,
    },
    /// No process: print the text and end red (rc 1).
    Fail { text: String },
}

/// The command of a step: what runs, the words gates.sh shows for it (`$*` of `step()`, the last column of a finding line) and the bridge it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub action: Action,
    pub display: String,
    pub bridge: Option<&'static str>,
}

fn words(head: &[&str], tail: &[String]) -> Vec<String> {
    head.iter()
        .map(|w| (*w).to_string())
        .chain(tail.iter().cloned())
        .collect()
}

impl CommandSpec {
    /// A plain cargo call (ported: no bridge).
    #[must_use]
    pub fn cargo(arguments: &[String]) -> CommandSpec {
        CommandSpec {
            display: words(&["cargo"], arguments).join(" "),
            action: Action::Process {
                program: "cargo".into(),
                arguments: arguments.to_vec(),
                environment: Vec::new(),
                drop_locked: true,
            },
            bridge: None,
        }
    }

    /// A bridge to a bash script of the tool: `bash <script> <arguments>`.
    #[must_use]
    pub fn script(bridge: &'static str, script: &Path, arguments: &[String]) -> CommandSpec {
        let all = words(&[], &[script.display().to_string()])
            .into_iter()
            .chain(arguments.iter().cloned())
            .collect::<Vec<_>>();
        CommandSpec {
            display: words(&["bash"], &all).join(" "),
            action: Action::Process {
                program: "bash".into(),
                arguments: all,
                environment: Vec::new(),
                drop_locked: false,
            },
            bridge: Some(bridge),
        }
    }

    /// A bridge to a python script of the tool: `python3 -I <script> <arguments>`.
    #[must_use]
    pub fn python(bridge: &'static str, script: &Path, arguments: &[String]) -> CommandSpec {
        let all = words(&["-I"], &[script.display().to_string()])
            .into_iter()
            .chain(arguments.iter().cloned())
            .collect::<Vec<_>>();
        CommandSpec {
            display: words(&["python3"], &all).join(" "),
            action: Action::Process {
                program: "python3".into(),
                arguments: all,
                environment: Vec::new(),
                drop_locked: false,
            },
            bridge: Some(bridge),
        }
    }

    /// A bridge to a shell function of a sourced helper file: `bash -c 'set -uo pipefail; . <library>; <function> "$@"'`, with `set -u` and
    /// `pipefail` as inside gates.sh. The display is `<function> <arguments>`, as `step()` shows it.
    #[must_use]
    pub fn function(
        bridge: &'static str,
        library: &Path,
        function: &str,
        arguments: &[String],
    ) -> CommandSpec {
        let body = format!("set -uo pipefail; . \"$0\"; {function} \"$@\"");
        let all = words(&["-c", &body], &[library.display().to_string()])
            .into_iter()
            .chain(arguments.iter().cloned())
            .collect();
        CommandSpec {
            display: words(&[function], arguments).join(" "),
            action: Action::Process {
                program: "bash".into(),
                arguments: all,
                environment: Vec::new(),
                drop_locked: false,
            },
            bridge: Some(bridge),
        }
    }

    /// A step that is red by itself (no process): gates.sh runs `bash -c 'echo <text>; exit 1'` for it; `display` is that command.
    #[must_use]
    pub fn fail(display: String, text: String) -> CommandSpec {
        CommandSpec {
            action: Action::Fail { text },
            display,
            bridge: None,
        }
    }

    /// The same command with one more environment entry for the process.
    #[must_use]
    pub fn with_environment(mut self, key: &str, value: &str) -> CommandSpec {
        if let Action::Process { environment, .. } = &mut self.action {
            environment.push((key.into(), value.into()));
        }
        self
    }
}

/// One step of the run (Command): the runner asks `applies` and then runs `command`.
pub trait Step {
    /// The name of the `gate <name>: rc=` line and of the finding.
    fn name(&self) -> &str;
    fn severity(&self) -> Severity;
    /// The condition of gates.sh around this step (Strategy).
    fn applies(&self, subject: &Subject) -> Applies;
    /// The command with its arguments for this subject.
    fn command(&self, subject: &Subject) -> CommandSpec;
}

type Decide = Box<dyn Fn(&Subject) -> Applies>;
type Build = Box<dyn Fn(&Subject) -> CommandSpec>;

/// The one implementation of [`Step`] the plan uses: two functions over the subject.
pub struct PlanStep {
    name: String,
    severity: Severity,
    decide: Decide,
    build: Build,
}

impl PlanStep {
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        severity: Severity,
        decide: impl Fn(&Subject) -> Applies + 'static,
        build: impl Fn(&Subject) -> CommandSpec + 'static,
    ) -> PlanStep {
        PlanStep {
            name: name.into(),
            severity,
            decide: Box::new(decide),
            build: Box::new(build),
        }
    }
}

impl Step for PlanStep {
    fn name(&self) -> &str {
        &self.name
    }
    fn severity(&self) -> Severity {
        self.severity
    }
    fn applies(&self, subject: &Subject) -> Applies {
        (self.decide)(subject)
    }
    fn command(&self, subject: &Subject) -> CommandSpec {
        (self.build)(subject)
    }
}
