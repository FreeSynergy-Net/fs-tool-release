//! Pattern: Chain of Responsibility (the late links of the plan: the lint job and msrv of `--like-ci`, the full audit of `--audit`, the guard).

use super::plan::cargo_gate;
use super::step::{Action, Applies, CommandSpec, PlanStep, Severity, Step};
use super::subject::{Subject, AUDIT_PROFILES, CLIPPY_TAIL};

const STANDARD_MODE: &str = "standard mode (no --like-ci)";

fn like_ci(subject: &Subject) -> Applies {
    Applies::when(subject.flags.like_ci, STANDARD_MODE)
}

/// Like-ci, then the extra condition.
fn like_ci_and(subject: &Subject, condition: bool, reason: &str) -> Applies {
    match like_ci(subject) {
        Applies::Yes => Applies::when(condition, reason),
        other @ Applies::No(_) => other,
    }
}

fn lint_function(name: &'static str, function: &'static str) -> impl Fn(&Subject) -> CommandSpec {
    move |s| {
        CommandSpec::function(
            name,
            &s.script("lib_gates_list.sh"),
            function,
            &[s.root_text()],
        )
    }
}

fn windows_clippy(s: &Subject) -> CommandSpec {
    let target = s.windows_target.clone().unwrap_or_default();
    let mut arguments: Vec<String> = [
        "clippy",
        "--workspace",
        "--all-targets",
        "--all-features",
        "--locked",
        "--keep-going",
        "--target",
        &target,
        "--",
    ]
    .iter()
    .map(|w| (*w).to_string())
    .collect();
    arguments.extend(CLIPPY_TAIL.iter().map(|w| (*w).to_string()));
    CommandSpec::cargo(&arguments)
}

fn msrv_floor(s: &Subject) -> CommandSpec {
    let have = s.msrv.clone().unwrap_or_default();
    let floor = s.msrv_floor.clone().unwrap_or_default();
    let text = format!("rust-version {have} is below the floor {floor} (data/msrv.toml): raise it");
    CommandSpec::fail(format!("bash -c echo \"{text}\"; exit 1"), text)
}

/// The msrv check, ported: `cargo check --all-targets [--locked]` with the PATH of the caller and the msrv toolchain.
fn msrv(s: &Subject) -> CommandSpec {
    let version = s.msrv_effective().unwrap_or_default();
    let mut arguments = vec!["check".to_string(), "--all-targets".to_string()];
    if !s.library {
        arguments.push("--locked".into());
    }
    CommandSpec {
        display: format!(
            "env PATH={} RUSTUP_TOOLCHAIN={version} bash -c if [ \"$FS_GATES_LOCK_MODE\" = library ]; then exec cargo check --all-targets; else exec cargo check --all-targets --locked; fi",
            s.caller_path
        ),
        action: Action::Process {
            program: "cargo".into(),
            arguments,
            environment: vec![
                ("PATH".into(), s.caller_path.clone()),
                ("RUSTUP_TOOLCHAIN".into(), version),
            ],
            drop_locked: false,
        },
        bridge: None,
    }
}

fn audit_step(profile: &'static str) -> PlanStep {
    PlanStep::new(
        format!("test-{profile}"),
        Severity::Error,
        move |s| {
            if !s.flags.full_audit {
                return Applies::no("no full audit (--audit)");
            }
            match cargo_gate(s) {
                Applies::Yes => Applies::when(
                    s.defined_profiles.contains(profile),
                    &format!("profile {profile} not defined in .config/nextest.toml"),
                ),
                other @ Applies::No(_) => other,
            }
        },
        move |s| {
            let arguments: Vec<String> = [
                "--only-profile",
                profile,
                "--workspace",
                "--all-features",
                "--locked",
            ]
            .iter()
            .map(|w| (*w).to_string())
            .collect();
            CommandSpec::script("audit-profile", &s.script("test-gate.sh"), &arguments)
        },
    )
}

/// The steps after bin-build: shellcheck, actionlint, clippy-windows, selftests, msrv-floor, msrv, then the full audit.
pub(super) fn late_steps(_subject: &Subject) -> Vec<Box<dyn Step>> {
    let mut steps: Vec<Box<dyn Step>> = vec![
        Box::new(PlanStep::new(
            "shellcheck",
            Severity::Lint,
            |s| like_ci_and(s, s.tools.shellcheck, "shellcheck not found"),
            lint_function("shellcheck", "gates_lint_shell"),
        )),
        Box::new(PlanStep::new(
            "actionlint",
            Severity::Lint,
            |s| {
                like_ci_and(
                    s,
                    s.layout.workflows && s.tools.actionlint,
                    "no .github/workflows or actionlint not found",
                )
            },
            lint_function("actionlint", "gates_lint_actions"),
        )),
        Box::new(PlanStep::new(
            "clippy-windows",
            Severity::Lint,
            |s| match like_ci_and(s, !s.data_mode(), "data mode: Cargo gate") {
                Applies::Yes => Applies::when(
                    s.windows_target.is_some() && s.windows_cfg,
                    "no windows target installed or no Windows cfg code",
                ),
                other @ Applies::No(_) => other,
            },
            windows_clippy,
        )),
        Box::new(PlanStep::new(
            "selftests",
            Severity::Error,
            |s| match like_ci(s) {
                Applies::Yes if s.flags.no_test => Applies::not_run("--no-test"),
                Applies::Yes => {
                    Applies::when(s.layout.lint_workflow, "no .github/workflows/lint.yml")
                }
                other @ Applies::No(_) => other,
            },
            lint_function("selftests", "gates_lint_selftests"),
        )),
        Box::new(PlanStep::new(
            "msrv-floor",
            Severity::Error,
            |s| {
                like_ci_and(
                    s,
                    s.msrv_below_floor(),
                    "rust-version is not below the floor",
                )
            },
            msrv_floor,
        )),
        Box::new(PlanStep::new(
            "msrv",
            Severity::Error,
            |s| {
                like_ci_and(
                    s,
                    s.msrv_effective().is_some() && s.tools.rustup,
                    "no rust-version in Cargo.toml or no rustup",
                )
            },
            msrv,
        )),
    ];
    steps.extend(
        AUDIT_PROFILES
            .iter()
            .map(|p| Box::new(audit_step(p)) as Box<dyn Step>),
    );
    steps
}

/// The guard step: the snapshots of the start and the end are equal (bridged, `gates_guard_compare`).
#[must_use]
pub fn guard_step() -> PlanStep {
    PlanStep::new(
        "guard",
        Severity::Error,
        |_| Applies::Yes,
        |s| {
            CommandSpec::function(
                "guard",
                &s.script("lib_gates_guard.sh"),
                "gates_guard_compare",
                &[
                    s.snapshot_start.display().to_string(),
                    s.snapshot_end.display().to_string(),
                ],
            )
        },
    )
}

/// What did not run in the full audit (`inspection_notrun` of gates.sh): `stage|place|rc|kind` per line; empty without `--audit` or in data mode.
#[must_use]
pub fn audit_not_run(s: &Subject) -> Vec<String> {
    if !s.flags.full_audit || s.data_mode() {
        return Vec::new();
    }
    let mut lines: Vec<String> = AUDIT_PROFILES
        .iter()
        .filter(|p| !s.defined_profiles.contains(**p))
        .map(|p| format!("test-{p}|.config/nextest.toml|-|not-run"))
        .collect();
    if s.windows_target.is_none() {
        lines.push("clippy-windows|-|-|not-run".into());
    }
    if !s.tools.shellcheck {
        lines.push("shellcheck|-|-|not-run".into());
    }
    if s.layout.workflows && !s.tools.actionlint {
        lines.push("actionlint|-|-|not-run".into());
    }
    lines
}
