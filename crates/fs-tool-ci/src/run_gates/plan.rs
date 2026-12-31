//! Pattern: Chain of Responsibility (the steps of gates.sh in its order, each with its own condition; the runner walks the chain and every step runs or says why not).
//!
//! The order and the conditions are the ones of scripts/gates.sh (lines 196-304 on main bc5eb9e8); the late part (lint job, msrv, full audit, guard) is in `plan_late.rs`.

use super::plan_late;
use super::step::{Applies, CommandSpec, PlanStep, Severity, Step};
use super::subject::{LandSelection, Subject, CLIPPY_TAIL};

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_string()).collect()
}

fn joined(parts: &[&[String]]) -> Vec<String> {
    parts.iter().flat_map(|p| p.iter().cloned()).collect()
}

/// The skip of every Cargo gate in data or docs-only mode.
pub(super) fn cargo_gate(subject: &Subject) -> Applies {
    Applies::when(
        !subject.data_mode(),
        "data mode (no Cargo.toml at the root, no Rust file anywhere): Cargo gate",
    )
}

/// A Cargo gate that is a test run: skipped with `--no-test` too.
fn test_gate(subject: &Subject, evidence: bool) -> Applies {
    match cargo_gate(subject) {
        Applies::Yes if subject.flags.no_test && evidence => Applies::not_run("--no-test"),
        Applies::Yes if subject.flags.no_test => Applies::no("--no-test"),
        other => other,
    }
}

fn kind_step(name: &'static str, function: &'static str, wanted: fn(&Subject) -> bool) -> PlanStep {
    PlanStep::new(
        name,
        Severity::Error,
        move |s| Applies::when(wanted(s), "not this repo kind (see the root files)"),
        move |s| {
            CommandSpec::function(
                name,
                &s.script("lib_gates_list.sh"),
                function,
                &[s.root_text()],
            )
        },
    )
}

fn script_step(
    name: &'static str,
    severity: Severity,
    file: &'static str,
    decide: fn(&Subject) -> Applies,
) -> PlanStep {
    PlanStep::new(name, severity, decide, move |s| {
        CommandSpec::script(name, &s.script(file), &[s.root_text()])
    })
}

/// `test` and `doctest`: test-gate.sh with the selection.
fn test_arguments(s: &Subject) -> Vec<String> {
    let then: Vec<String> = s
        .also_profile
        .iter()
        .flat_map(|p| strings(&["--then-profile", p]))
        .collect();
    let profile: Vec<String> = s
        .nextest_profile
        .iter()
        .flat_map(|p| strings(&["--profile", p]))
        .collect();
    joined(&[
        &then,
        &profile,
        &s.selection,
        &strings(&["--all-features", "--locked"]),
        &s.skip_test,
    ])
}

fn clippy_arguments(head: &[&str], s: &Subject) -> Vec<String> {
    joined(&[
        &strings(head),
        &s.selection,
        &strings(&[
            "--all-targets",
            "--all-features",
            "--locked",
            "--keep-going",
            "--",
        ]),
        &strings(&CLIPPY_TAIL),
    ])
}

fn early_steps() -> Vec<Box<dyn Step>> {
    vec![
        Box::new(script_step(
            "identity",
            Severity::Error,
            "identity-check",
            |_| Applies::Yes,
        )),
        Box::new(kind_step("data-mode", "gates_data_mode_check", |s| {
            !s.layout.cargo_toml && (s.layout.scaffold_toml || s.layout.commands_toml)
        })),
        Box::new(kind_step("docs-only", "gates_docs_only_check", |s| {
            !s.layout.cargo_toml && !s.layout.scaffold_toml && !s.layout.commands_toml
        })),
        Box::new(PlanStep::new("fmt", Severity::Style, cargo_gate, |_| {
            CommandSpec::cargo(&strings(&["fmt", "--check"]))
        })),
        Box::new(PlanStep::new("clippy", Severity::Lint, cargo_gate, |s| {
            CommandSpec::cargo(&clippy_arguments(&["clippy"], s))
        })),
        Box::new(PlanStep::new(
            "test",
            Severity::Error,
            |s| test_gate(s, true),
            |s| CommandSpec::script("test", &s.script("test-gate.sh"), &test_arguments(s)),
        )),
        Box::new(PlanStep::new(
            "doctest",
            Severity::Error,
            |s| test_gate(s, true),
            |s| {
                let arguments = joined(&[
                    &strings(&["--doc"]),
                    &s.selection,
                    &strings(&["--all-features", "--locked", "--no-fail-fast"]),
                ]);
                CommandSpec::script("doctest", &s.script("test-gate.sh"), &arguments)
            },
        )),
        Box::new(PlanStep::new(
            "cfg-test",
            Severity::Error,
            |s| test_gate(s, false),
            |s| {
                let arguments = joined(&[
                    &strings(&["test", &s.root_text(), "--"]),
                    &s.selection,
                    &strings(&["--all-features", "--locked"]),
                    &s.skip_test,
                ]);
                CommandSpec::script("cfg-test", &s.script("test-cfg-gate.sh"), &arguments)
            },
        )),
        Box::new(PlanStep::new(
            "cfg-clippy",
            Severity::Lint,
            |s| test_gate(s, false),
            |s| {
                let head = ["clippy", &s.root_text(), "--"].map(str::to_string);
                let rest = clippy_arguments(&[], s);
                CommandSpec::script(
                    "cfg-clippy",
                    &s.script("test-cfg-gate.sh"),
                    &joined(&[&head, &rest]),
                )
            },
        )),
    ]
}

/// The landing-head runs `test-<profile>` (`gates_land_steps`): one step per profile of `FS_GATES_LAND_PROFILES`.
fn land_steps(subject: &Subject) -> Vec<Box<dyn Step>> {
    let mut steps: Vec<Box<dyn Step>> = Vec::new();
    for profile in &subject.land_profiles {
        let decided = profile.clone();
        let built = profile.clone();
        steps.push(Box::new(PlanStep::new(
            format!("test-{profile}"),
            Severity::Error,
            move |s| match test_gate(s, false) {
                Applies::Yes => match &s.land_selection {
                    LandSelection::Nothing(reason) => Applies::not_run(reason.clone()),
                    _ if !s.defined_profiles.contains(&decided) => Applies::not_run(format!(
                        "profile {decided} not defined in .config/nextest.toml"
                    )),
                    _ => Applies::Yes,
                },
                other @ Applies::No(_) => other,
            },
            move |s| {
                let selection = match &s.land_selection {
                    LandSelection::Packages(names) => names
                        .iter()
                        .flat_map(|n| ["-p".to_string(), n.clone()])
                        .collect(),
                    _ => strings(&["--workspace"]),
                };
                let arguments = joined(&[
                    &strings(&["--only-profile", &built]),
                    &selection,
                    &strings(&["--all-features", "--locked"]),
                ]);
                CommandSpec::script("land-profile", &s.script("test-gate.sh"), &arguments)
            },
        )));
    }
    steps
}

fn middle_steps() -> Vec<Box<dyn Step>> {
    vec![
        Box::new(PlanStep::new(
            "rust-rules",
            Severity::Rule,
            |_| Applies::Yes,
            |s| {
                CommandSpec::python(
                    "rust-rules",
                    &s.script("check_rust_rules.py"),
                    &[s.root_text()],
                )
            },
        )),
        Box::new(script_step(
            "lock",
            Severity::Error,
            "gates-lock.sh",
            |_| Applies::Yes,
        )),
        Box::new(script_step(
            "sources",
            Severity::Error,
            "sources-gate.sh",
            library,
        )),
        Box::new(script_step(
            "package-line",
            Severity::Error,
            "package-line.sh",
            library,
        )),
        Box::new(script_step(
            "files",
            Severity::Error,
            "gates-files.sh",
            |_| Applies::Yes,
        )),
        Box::new(script_step(
            "commands",
            Severity::Error,
            "commands-gate.sh",
            |s| {
                let data = s.data_mode() && s.layout.commands_toml;
                let hybrid = !s.data_mode() && s.layout.cargo_toml && s.layout.sheet_commands_toml;
                Applies::when(
                    data || hybrid,
                    "no commands.toml (data mode) and no sheet/commands.toml (hybrid)",
                )
            },
        )),
        Box::new(script_step(
            "licence",
            Severity::Error,
            "licence-gate.sh",
            cargo_gate,
        )),
        Box::new(script_step(
            "doors",
            Severity::Error,
            "doors-gate.sh",
            cargo_gate,
        )),
        Box::new(script_step(
            "bin-build",
            Severity::Error,
            "bin-build-gate.sh",
            cargo_gate,
        )),
    ]
}

fn library(subject: &Subject) -> Applies {
    Applies::when(
        subject.library,
        "not library mode (a committed Cargo.lock or a binary target)",
    )
}

/// Every step of the run in the order of gates.sh, without the guard (the runner runs it after the end snapshot, [`plan_late::guard_step`]).
#[must_use]
pub fn plan(subject: &Subject) -> Vec<Box<dyn Step>> {
    let mut steps = early_steps();
    steps.extend(land_steps(subject));
    steps.extend(middle_steps());
    steps.extend(plan_late::late_steps(subject));
    steps
}

pub use plan_late::{audit_not_run, guard_step};
