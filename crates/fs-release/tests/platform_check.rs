//! `platform-check`: the table and the exit code, with a faked rustc/cargo (a compile error is a row and rc 0, NOT RUN is never green and rc 1).

use std::cell::Cell;
use std::io;
use std::path::Path;
use std::time::Duration;

use fs_release::platform_check::{check, exit_code, table, Request, Row, PLATFORMS};
use fs_release_chain::sys::{Cmd, FakeClock, Out, Runner};

/// Pattern: Test Double (answers like rustc, xcrun, the lock rule and cargo of a three crate workspace).
struct Fake {
    libdir: String,
    checks: Cell<u32>,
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
            ("cargo", "check") => {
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
    let dir = tempfile::tempdir().unwrap();
    if target_installed {
        std::fs::write(dir.path().join("libcore-1.rlib"), "").unwrap();
    }
    let fake = Fake {
        libdir: dir.path().display().to_string(),
        checks: Cell::new(0),
    };
    let req = Request {
        root: dir.path().to_path_buf(),
        target: "aarch64-apple-ios".into(),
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
fn the_matrix_of_the_workflow_names_exactly_the_known_platforms() {
    let p =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows/_platform-check.yml");
    let w: serde_norway::Value =
        serde_norway::from_str(&std::fs::read_to_string(p).unwrap()).unwrap();
    let matrix: Vec<&str> = w["jobs"]["platform"]["strategy"]["matrix"]["include"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|e| e["target"].as_str().unwrap())
        .collect();
    let known: Vec<&str> = PLATFORMS.iter().map(|p| p.target()).collect();
    assert_eq!(matrix, known);
}
