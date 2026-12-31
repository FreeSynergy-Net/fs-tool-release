//! Pattern: Arrange-Act-Assert with stub scripts (`run-gates`: the runner of `step()`: rc of the command itself, the whole output, the finding line,
//! the skip line, fail closed for a missing program, a missing bash, a timeout and a panic).
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use fs_tool_ci::run_gates::environment::Environment;
use fs_tool_ci::run_gates::execute::{execute, Execution, TIMED_OUT};
use fs_tool_ci::run_gates::runner::{Collected, Runner, PANICKED};
use fs_tool_ci::run_gates::step::{Action, Applies, CommandSpec, PlanStep, Severity, Step};
use fs_tool_ci::run_gates::subject::Subject;

fn stub(folder: &Path, name: &str, body: &str) -> PathBuf {
    let path = folder.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write stub");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("mode");
    path
}

fn process(program: &Path, arguments: &[&str], drop_locked: bool) -> CommandSpec {
    CommandSpec {
        action: Action::Process {
            program: program.display().to_string(),
            arguments: arguments.iter().map(|a| (*a).to_string()).collect(),
            environment: vec![("STUB_VALUE".into(), "seen".into())],
            drop_locked,
        },
        display: format!("{} {}", program.display(), arguments.join(" ")),
        bridge: None,
    }
}

fn execution<'a>(root: &'a Path, environment: &'a Environment, timeout: Duration) -> Execution<'a> {
    Execution {
        root,
        environment,
        library: true,
        timeout,
        echo: false,
    }
}

#[test]
fn r1_the_rc_is_the_one_of_the_command_and_the_output_is_whole() {
    let dir = tempfile::tempdir().expect("tempdir");
    let script = stub(
        dir.path(),
        "red.sh",
        "echo out \"$STUB_VALUE\" \"$@\"; echo err >&2; exit 3",
    );
    let environment = Environment::default();
    let ran = execute(
        "x",
        &process(&script, &["--locked", "a"], true),
        &execution(dir.path(), &environment, Duration::from_secs(30)),
    );
    assert_eq!(ran.rc, 3);
    assert!(ran.output.contains("out seen a"), "{}", ran.output);
    assert!(
        !ran.output.contains("--locked"),
        "library mode drops --locked: {}",
        ran.output
    );
    assert!(
        ran.output.contains("err"),
        "stderr is part of the output: {}",
        ran.output
    );
    let kept = execute(
        "x",
        &process(&script, &["--locked"], false),
        &execution(dir.path(), &environment, Duration::from_secs(30)),
    );
    assert!(
        kept.output.contains("--locked"),
        "a bridge keeps --locked: {}",
        kept.output
    );
}

#[test]
fn r2_fail_closed_missing_program_missing_bash_timeout_and_fail_action() {
    let dir = tempfile::tempdir().expect("tempdir");
    let environment = Environment::default();
    let missing = execute(
        "x",
        &process(&dir.path().join("nope"), &[], false),
        &execution(dir.path(), &environment, Duration::from_secs(5)),
    );
    assert_eq!(missing.rc, 127);
    assert!(missing.output.contains("could not start"));
    let slow = stub(dir.path(), "slow.sh", "sleep 5");
    let timed = execute(
        "slow",
        &process(&slow, &[], false),
        &execution(dir.path(), &environment, Duration::from_secs(1)),
    );
    assert_eq!(timed.rc, TIMED_OUT);
    assert!(timed.output.contains("ran longer than"));
    let mut no_bash = Environment::default();
    no_bash.set("PATH", dir.path().display().to_string());
    let bridged = CommandSpec::script("lock", &dir.path().join("gates-lock.sh"), &[]);
    let red = execute(
        "lock",
        &bridged,
        &execution(dir.path(), &no_bash, Duration::from_secs(5)),
    );
    assert_eq!(red.rc, 127);
    assert!(red.output.contains("needs bash"), "{}", red.output);
    let fail = CommandSpec::fail("bash -c echo no; exit 1".into(), "no".into());
    assert_eq!(
        execute(
            "f",
            &fail,
            &execution(dir.path(), &environment, Duration::from_secs(5))
        )
        .rc,
        1
    );
}

/// Pattern: Test Double (a step whose command panics).
struct Panicking;

impl Step for Panicking {
    fn name(&self) -> &'static str {
        "boom"
    }
    fn severity(&self) -> Severity {
        Severity::Error
    }
    fn applies(&self, _: &Subject) -> Applies {
        Applies::Yes
    }
    fn command(&self, _: &Subject) -> CommandSpec {
        panic!("a step without an outcome")
    }
}

#[test]
fn r3_the_walk_records_rcs_findings_skips_and_panics_and_never_stops() {
    let dir = tempfile::tempdir().expect("tempdir");
    let work = dir.path().join("work");
    fs::create_dir(&work).expect("work");
    let green = stub(
        dir.path(),
        "green.sh",
        "echo '     Summary [   2.5s] 3 tests run'; echo '     Summary [ 1.0s] 1 test run'",
    );
    let red = stub(dir.path(), "red.sh", "exit 2");
    let (green_cmd, red_cmd) = (process(&green, &[], false), process(&red, &["--x"], false));
    let red_display = red_cmd.display.clone();
    let steps: Vec<Box<dyn Step>> = vec![
        Box::new(PlanStep::new(
            "lint-a",
            Severity::Lint,
            |_| Applies::no("standard mode"),
            |_| unreachable!(),
        )),
        Box::new(PlanStep::new(
            "green",
            Severity::Error,
            |_| Applies::Yes,
            move |_| green_cmd.clone(),
        )),
        Box::new(Panicking),
        Box::new(PlanStep::new(
            "red",
            Severity::Style,
            |_| Applies::Yes,
            move |_| red_cmd.clone(),
        )),
        Box::new(PlanStep::new(
            "test",
            Severity::Error,
            |_| Applies::not_run("--no-test"),
            |_| unreachable!(),
        )),
    ];
    let environment = Environment::default();
    let mut runner = Runner {
        execution: execution(dir.path(), &environment, Duration::from_secs(30)),
        work: &work,
        collected: Collected::default(),
    };
    runner.walk(&steps, &Subject::fake("/r"));
    let c = &runner.collected;
    let names: Vec<(&str, i32)> = c.records.iter().map(|r| (r.name.as_str(), r.rc)).collect();
    assert_eq!(names, [("green", 0), ("boom", PANICKED), ("red", 2)]);
    assert_eq!(
        c.findings,
        [
            "boom|error|101|(no command: the step panicked)".to_string(),
            format!("red|style|2|{red_display}"),
        ]
    );
    assert_eq!(c.skips, ["lint-a: standard mode", "test: --no-test"]);
    assert_eq!(c.records[0].nextest_seconds, Some(3.5));
    assert_eq!(
        fs::read_to_string(work.join("red.out.rc")).expect("rc file"),
        "2\n"
    );
    assert!(fs::read_to_string(work.join("green.out"))
        .expect("out")
        .contains("Summary"));
    assert_eq!(
        fs::read_to_string(work.join("skipped.out")).expect("evidence"),
        "gates-skipped: test (--no-test)\n"
    );
}
