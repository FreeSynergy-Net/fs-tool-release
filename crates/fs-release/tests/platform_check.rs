//! `platform-check`: the table and the exit code, with a faked rustc/cargo (a compile error is a row and rc 0, NOT RUN is never green and rc 1).

use std::cell::Cell;
use std::io;
use std::path::Path;
use std::time::Duration;

use fs_release::platform_check::targets::{TargetList, EMBEDDED};
use fs_release::platform_check::{check, exit_code, step_table, table, Request, Row, PLATFORMS};
use fs_release_chain::sys::{Cmd, FakeClock, Out, Runner};

/// Pattern: Test Double (answers like rustc, xcrun, the lock rule and cargo of a three crate workspace).
struct Fake {
    libdir: String,
    checks: Cell<u32>,
    /// The cargo subcommands seen, in order.
    steps: std::cell::RefCell<Vec<String>>,
}

impl Runner for Fake {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        let out = |code, stdout: &str, stderr: &str| {
            Ok(Out {
                code,
                stdout: stdout.into(),
                stderr: stderr.into(),
            })
        };
        let args: Vec<&str> = cmd.args.iter().map(String::as_str).collect();
        match (cmd.program.as_str(), args[0]) {
            ("rustc", _) => out(0, &self.libdir, ""),
            ("cargo", "metadata") => out(
                0,
                r#"{"packages":[{"name":"good"},{"name":"bad"},{"name":"killed"}]}"#,
                "",
            ),
            ("cargo", "check" | "clippy" | "test") => {
                self.steps.borrow_mut().push(args[0].into());
                self.checks.set(self.checks.get() + 1);
                match args[2] {
                    "bad" => out(101, "", "warning: an error-prone thing\nsrc/lib.rs:1:5: error[E0432]: unresolved a|b\nerror: could not compile\n"),
                    "killed" => out(-1, "", ""),
                    _ => out(0, "", ""),
                }
            }
            _ => out(0, "", ""),
        }
    }
}

fn run(packages: &[&str], target_installed: bool, limit: Duration) -> (Vec<Row>, u32) {
    run_step("check", packages, target_installed, limit)
}

fn run_step(
    step: &str,
    packages: &[&str],
    target_installed: bool,
    limit: Duration,
) -> (Vec<Row>, u32) {
    let dir = tempfile::tempdir().unwrap();
    if target_installed {
        std::fs::write(dir.path().join("libcore-1.rlib"), "").unwrap();
    }
    let fake = Fake {
        libdir: dir.path().display().to_string(),
        checks: Cell::new(0),
        steps: std::cell::RefCell::default(),
    };
    let req = Request {
        root: dir.path().to_path_buf(),
        target: "aarch64-apple-ios".into(),
        step: step.into(),
        packages: packages.iter().map(ToString::to_string).collect(),
        platforms: PLATFORMS,
        ndk: None,
        time_limit: limit,
    };
    let rows = check(&req, &fake, &FakeClock::default(), &mut |_| {});
    (rows, fake.checks.get())
}

const HOUR: Duration = Duration::from_secs(3600);

#[test]
fn a_compile_error_is_a_row_and_not_red() {
    let (rows, checks) = run(&["good", "bad"], true, HOUR);
    let t = table("aarch64-apple-ios", &rows);
    assert!(t.contains("| good | green |\n"), "{t}");
    assert!(
        t.contains("| bad | src/lib.rs:1:5: error[E0432]: unresolved a\\|b |\n"),
        "{t}"
    );
    assert_eq!((exit_code(&rows), checks), (0, 2));
}

#[test]
fn every_member_is_checked_and_a_crash_or_unknown_name_is_not_run_and_red() {
    let (rows, checks) = run(&[], true, HOUR);
    let t = table("x", &rows);
    assert!(
        t.contains("| killed | NOT RUN: cargo ended with -1 |"),
        "{t}"
    );
    assert_eq!((rows.len(), exit_code(&rows), checks), (3, 1, 3));
    let (rows, checks) = run(&["nope"], true, HOUR);
    assert!(table("x", &rows).contains("| nope | NOT RUN: not a member"));
    assert_eq!((exit_code(&rows), checks), (1, 0));
}

#[test]
fn a_missing_target_or_a_passed_time_limit_is_never_green() {
    let (rows, checks) = run(&[], false, HOUR);
    let t = table("x", &rows);
    assert!(
        t.contains(
            "| (all crates) | NOT RUN: the Rust target aarch64-apple-ios is not installed |"
        ),
        "{t}"
    );
    assert!(!t.contains("| green |"), "{t}");
    assert_eq!((exit_code(&rows), checks), (1, 0));
    let (rows, checks) = run(&["good"], true, Duration::ZERO);
    assert!(table("x", &rows).contains("| good | NOT RUN: not reached (time limit) |"));
    assert_eq!((exit_code(&rows), checks), (1, 0));
    assert_eq!(exit_code(&[]), 1);
}

#[test]
fn a_step_runs_its_own_cargo_subcommand_and_has_its_own_table() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("libcore-1.rlib"), "").unwrap();
    let fake = Fake {
        libdir: dir.path().display().to_string(),
        checks: Cell::new(0),
        steps: std::cell::RefCell::default(),
    };
    let mut req = Request {
        root: dir.path().to_path_buf(),
        target: "aarch64-apple-darwin".into(),
        step: "clippy".into(),
        packages: vec!["good".into(), "bad".into()],
        platforms: PLATFORMS,
        ndk: None,
        time_limit: HOUR,
    };
    let rows = check(&req, &fake, &FakeClock::default(), &mut |_| {});
    req.step = "test".into();
    let rows_test = check(&req, &fake, &FakeClock::default(), &mut |_| {});
    assert_eq!(*fake.steps.borrow(), ["clippy", "clippy", "test", "test"]);
    let (a, b) = (
        step_table("aarch64-apple-darwin", "clippy", &rows),
        step_table("aarch64-apple-darwin", "test", &rows_test),
    );
    assert!(
        a.starts_with("### platform-check aarch64-apple-darwin (cargo clippy, information)"),
        "{a}"
    );
    assert!(
        b.starts_with("### platform-check aarch64-apple-darwin (cargo test, information)"),
        "{b}"
    );
    assert!(table("t", &rows).contains("(cargo check only, information)"));
    // an information run of a missing target is NOT RUN, never green, whatever the step
    let (rows, _) = run_step("test", &["good"], false, HOUR);
    assert!(!step_table("t", "test", &rows).contains("| green |"));
    assert_eq!(exit_code(&rows), 1);
}

#[test]
fn the_data_file_names_exactly_the_known_platforms_and_drives_the_matrix() {
    let list = TargetList::parse(EMBEDDED).unwrap();
    let data: Vec<&str> = list.target.iter().map(|t| t.name.as_str()).collect();
    let known: Vec<&str> = PLATFORMS.iter().map(|p| p.target()).collect();
    assert_eq!(data, known);
    assert_eq!(list.steps_of("aarch64-apple-darwin"), ["clippy", "test"]);
    assert_eq!(list.steps_of("wasm32-wasip2"), ["check"]);
    assert_eq!(list.steps_of("unlisted"), ["check"]);
    let m: serde_json::Value = serde_json::from_str(&list.matrix_json()).unwrap();
    assert_eq!(m.as_array().unwrap().len(), known.len());
    assert_eq!(m[3]["runner"], "macos-15");
    assert_eq!(m[3]["target"], "aarch64-apple-darwin");
}

#[test]
fn a_bad_target_list_is_refused() {
    let one = |steps: &str| format!("[[target]]\nname = \"a\"\nrunner = \"r\"\nsteps = {steps}\n");
    assert!(TargetList::parse(&one("[\"check\"]")).is_ok());
    assert!(TargetList::parse(&one("[]"))
        .unwrap_err()
        .contains("no steps"));
    assert!(TargetList::parse(&one("[\"build\"]"))
        .unwrap_err()
        .contains("unknown step"));
    let twice = format!("{}{}", one("[\"check\"]"), one("[\"test\"]"));
    assert!(TargetList::parse(&twice).unwrap_err().contains("twice"));
}

#[test]
fn the_workflow_takes_its_matrix_from_the_data_file() {
    let p =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/_platform-check.yml");
    let text = std::fs::read_to_string(p).unwrap();
    assert!(
        text.contains("--print-matrix"),
        "the setup job prints the matrix"
    );
    assert!(text.contains("fromJSON(needs.targets.outputs.matrix)"));
    assert!(
        !text.contains("target: aarch64"),
        "no target is named in the yml any more"
    );
}

#[test]
fn print_matrix_needs_no_target() {
    // the workflow `_platform-check.yml` runs exactly `platform-check --print-matrix` (no --target): clap must not ask for one (run 51396643514 failed on it)
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fs-release"))
        .args(["platform-check", "--print-matrix"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json = String::from_utf8(out.stdout).unwrap();
    assert!(json.trim_start().starts_with('['), "a JSON list: {json}");
}
