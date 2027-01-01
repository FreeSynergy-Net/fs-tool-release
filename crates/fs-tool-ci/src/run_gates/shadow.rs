//! Pattern: Proxy (the shadow run: the old scripts/gates.sh and this binary on the same checkout, each with its own target dir; the old rc decides).
//!
//! R4: every difference in step names, rc per step and finding lines is one `shadow-diff:` line, then the count; it never changes the rc. R5: a guard
//! snapshot before and after each system; a system that changed the checkout is a `shadow-diff:` line as well. The output of the old run is passed on
//! as it is (its `gates-finding:` lines are the ones that count); the output of the new run follows with the prefix `shadow-new| `.

use std::path::{Path, PathBuf};

use super::diff::{differences, read_printed};
use super::environment::Environment;
use super::execute::{execute, Execution, Outcome};
use super::guard;
use super::session::{scratch_base, Leftover, Request};
use super::step::{Action, CommandSpec};

/// The flag words for one of the two systems: the old `scripts/gates.sh` still spells the full audit with its own German flag, the binary says `--audit`.
fn flags_of(request: &Request, old_script: bool) -> Vec<String> {
    let flags = request.flags;
    let mut words = Vec::new();
    if flags.full_audit {
        words.push(if old_script { "--inspection" } else { "--audit" }.to_string());
    } else if flags.no_test {
        words.push("--no-test".to_string());
    } else if flags.like_ci {
        words.push("--like-ci".to_string());
    }
    if flags.library_demanded {
        words.push("--library".to_string());
    }
    words
}

fn process(program: &str, arguments: Vec<String>, target: &Path) -> CommandSpec {
    CommandSpec {
        display: format!("{program} {}", arguments.join(" ")),
        action: Action::Process {
            program: program.into(),
            arguments,
            environment: vec![("CARGO_TARGET_DIR".into(), target.display().to_string())],
            drop_locked: false,
        },
        bridge: None,
    }
}

/// The target dirs: under the `CARGO_TARGET_DIR` of the caller, else `RUNNER_TEMP` in CI, else the scratch folder; kept between runs (the build cache).
fn target_base(environment: &Environment) -> PathBuf {
    environment.non_empty("CARGO_TARGET_DIR").map_or_else(
        || {
            let base = if environment.non_empty("CI").is_some() {
                environment
                    .non_empty("RUNNER_TEMP")
                    .unwrap_or_else(|| scratch_base(environment))
            } else {
                scratch_base(environment)
            };
            PathBuf::from(base).join("gates-shadow-target")
        },
        PathBuf::from,
    )
}

/// Prints every difference as one `shadow-diff:` line and the count (R4, R5).
fn print_differences(old: &Outcome, new: &Outcome, snapshots: &[PathBuf]) {
    let mut lines = differences(
        &read_printed(&old.output),
        &read_printed(&new.output),
        old.rc,
        new.rc,
    );
    if !guard::same(&snapshots[0], &snapshots[1]) {
        lines.push(
            "guard: the old run changed the checkout (snapshot before and after differ)".into(),
        );
    }
    if !guard::same(&snapshots[1], &snapshots[2]) {
        lines.push(
            "guard: the new run changed the checkout (snapshot before and after differ)".into(),
        );
    }
    for line in &lines {
        println!("shadow-diff: {line}");
    }
    println!(
        "shadow: {} difference(s); the old gate decides (rc {})",
        lines.len(),
        old.rc
    );
}

/// The shadow run; the exit code is the one of the old gate (2 when the input is bad).
pub(super) fn run(request: &Request) -> i32 {
    let environment = Environment::default();
    let (Ok(root), Ok(tool)) = (
        std::path::absolute(&request.root),
        std::path::absolute(&request.tool),
    ) else {
        eprintln!("gates FAILED: the root or the tool folder cannot be read");
        return 2;
    };
    let gates = tool.join("scripts/gates.sh");
    if !root.is_dir() || !gates.is_file() {
        eprintln!(
            "gates FAILED: shadow needs a folder as root and a tool checkout with scripts/gates.sh"
        );
        return 2;
    }
    let folder = match guard::snapshot_folder(&environment, &root) {
        Ok(folder) => folder,
        Err(text) => {
            eprintln!("{text}");
            return 2;
        }
    };
    let pid = std::process::id();
    let snapshots: Vec<PathBuf> = ["start", "old", "new"]
        .iter()
        .map(|s| folder.join(format!("shadow.{pid}.{s}")))
        .collect();
    let _leftovers = Leftover(snapshots.clone());
    let scripts = tool.join("scripts");
    if let Err(text) = guard::snapshot(&environment, &scripts, &root, &snapshots[0]) {
        eprintln!("{text}");
        return 2;
    }
    let base = target_base(&environment);
    let timeout = request.timeout.saturating_mul(4);
    let mut old_arguments = vec![gates.display().to_string()];
    old_arguments.extend(flags_of(request, true));
    old_arguments.push(root.display().to_string());
    let loud = Execution {
        root: &root,
        environment: &environment,
        library: false,
        timeout,
        echo: true,
    };
    let old = execute(
        "shadow-old",
        &process("bash", old_arguments, &base.join("shadow-old")),
        &loud,
    );
    let _ = guard::snapshot(&environment, &scripts, &root, &snapshots[1]);
    let me =
        std::env::current_exe().map_or_else(|_| "fs-ci".to_string(), |p| p.display().to_string());
    let mut new_arguments = vec![
        "run-gates".to_string(),
        "--tool-dir".to_string(),
        tool.display().to_string(),
    ];
    new_arguments.push(format!(
        "--step-timeout-minutes={}",
        request.timeout.as_secs() / 60
    ));
    new_arguments.extend(flags_of(request, false));
    new_arguments.push(root.display().to_string());
    let quiet = Execution {
        echo: false,
        ..loud
    };
    let new = execute(
        "shadow-new",
        &process(&me, new_arguments, &base.join("shadow-new")),
        &quiet,
    );
    for line in new.output.lines() {
        println!("shadow-new| {line}");
    }
    let _ = guard::snapshot(&environment, &scripts, &root, &snapshots[2]);
    print_differences(&old, &new, &snapshots);
    old.rc
}
