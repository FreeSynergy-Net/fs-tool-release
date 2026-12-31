//! Pattern: Template Method (the skeleton of one gate run, as gates.sh: refuse bad input, prepare the environment, lock and snapshot, the lock rule, the facts, the steps, the end).
//!
//! The end of the run (guard, findings, evidence block, rc) is in `closing.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::closing;
use super::environment::Environment;
use super::execute::Execution;
use super::facts::{self, Given};
use super::guard::{self, Lock};
use super::plan::plan;
use super::runner::{Collected, Runner};
use super::subject::Flags;
use super::toolchain;

/// What the command line decided.
pub(super) struct Request {
    pub root: PathBuf,
    pub tool: PathBuf,
    pub flags: Flags,
    pub timeout: Duration,
}

/// A folder (or file) of this run that goes when the run ends, whatever the exit.
pub(super) struct Leftover(pub(super) Vec<PathBuf>);

impl Drop for Leftover {
    fn drop(&mut self) {
        for path in &self.0 {
            let removed = if path.is_dir() {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            };
            if removed.is_err() && path.exists() {
                eprintln!("gates: warning: could not remove {}", path.display());
            }
        }
    }
}

fn refuse(rc: i32, text: &str) -> i32 {
    eprintln!("{text}");
    rc
}

fn unique(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    format!("{prefix}.{}.{nanos:09}", std::process::id())
}

/// The base of the run folders outside CI: `TMPDIR_GATES`, else the scratch folder; never /tmp.
pub(super) fn scratch_base(environment: &Environment) -> String {
    environment
        .non_empty("TMPDIR_GATES")
        .unwrap_or_else(|| "/srv/FreeSynergy/.scratch".into())
}

/// The run folder and the uncommitted check of a local run (not in CI). Err = rc.
fn local_run(
    environment: &mut Environment,
    root: &Path,
    leftovers: &mut Vec<PathBuf>,
) -> Result<(), i32> {
    if environment.non_empty("CARGO_BUILD_JOBS").is_none() {
        environment.set("CARGO_BUILD_JOBS", "4");
    }
    let base = scratch_base(environment);
    if !Path::new(&base).is_absolute() {
        return Err(refuse(
            2,
            &format!("gates FAILED: TMPDIR_GATES must be an absolute path (got {base})"),
        ));
    }
    guard::sweep(Path::new(&base), "gates-run.");
    let folder = Path::new(&base).join(unique("gates-run"));
    fs::create_dir_all(&folder)
        .map_err(|e| refuse(1, &format!("gates FAILED: {}: {e}", folder.display())))?;
    leftovers.push(folder.clone());
    environment.set("TMPDIR", folder.display().to_string());
    let status = environment.capture(
        "git",
        &["status", "--porcelain", "--untracked-files=no"],
        root,
    );
    if !status.ok() || !status.stdout.trim().is_empty() {
        return Err(refuse(
            1,
            &format!("gates FAILED: uncommitted changes in {}", root.display()),
        ));
    }
    Ok(())
}

/// The lock rule (bridge `lock-mode`): true = library mode. Err = rc 1.
fn lock_mode(
    environment: &mut Environment,
    scripts: &Path,
    root: &Path,
    demanded: bool,
) -> Result<bool, i32> {
    let script = scripts.join("lock-mode.sh").display().to_string();
    let out = environment.capture("bash", &[&script, &root.display().to_string()], root);
    if !out.ok() {
        return Err(refuse(1, &format!("gates FAILED: the file list of {} could not be read (git ls-files), so the lock rule is unknown", root.display())));
    }
    let mode = out.stdout.trim().to_string();
    if mode == "library" {
        environment.set("FS_GATES_LOCK_MODE", "library");
        println!("gates: LIBRARY MODE (no committed Cargo.lock, no binary target): cargo runs without --locked, the lock check is skipped, the supply-chain rule runs as step sources");
        return Ok(true);
    }
    environment.set("FS_GATES_LOCK_MODE", "locked");
    if demanded {
        return Err(refuse(1, &format!("gates FAILED: --library was asked for, but this repo is not a library without a lock ({mode}); a committed lock keeps --locked, a program must commit its lock")));
    }
    Ok(false)
}

/// The checked inputs: the absolute root, the `scripts/` folder of the tool and the pinned toolchain of its `RUST_VERSION`. Err = rc 2.
fn inputs(request: &Request) -> Result<(PathBuf, PathBuf, String), i32> {
    let root = std::path::absolute(&request.root)
        .map_err(|_| refuse(2, "gates FAILED: the root cannot be read"))?;
    if !root.is_dir() {
        return Err(refuse(
            2,
            &format!("gates FAILED: {} is not a folder", root.display()),
        ));
    }
    let scripts = request.tool.join("scripts");
    let scripts = std::path::absolute(&scripts).unwrap_or(scripts);
    if !scripts.join("gates.sh").is_file() || !scripts.join("lib_gates_list.sh").is_file() {
        return Err(refuse(
            2,
            &format!(
                "gates FAILED: {} is no tool checkout (no scripts/gates.sh)",
                request.tool.display()
            ),
        ));
    }
    let pin = fs::read_to_string(scripts.join("../RUST_VERSION"))
        .map_err(|_| refuse(2, "gates FAILED: RUST_VERSION of the tool cannot be read"))?;
    Ok((
        root,
        scripts,
        pin.chars().filter(|c| !c.is_whitespace()).collect(),
    ))
}

/// One whole gate run; the exit code.
pub(super) fn run(request: &Request) -> i32 {
    let (root, scripts, pin) = match inputs(request) {
        Ok(checked) => checked,
        Err(rc) => return rc,
    };
    let mut environment = Environment::default();
    environment.set("RUSTUP_TOOLCHAIN", pin.clone());
    if environment.non_empty("GATES_ONLY_GUARD").is_some() {
        return refuse(2, "gates FAILED: GATES_ONLY_GUARD is the test switch of scripts/gates.sh only; run-gates does not take it");
    }
    let mut leftovers = Vec::new();
    if environment.non_empty("CI").is_none() {
        if let Err(rc) = local_run(&mut environment, &root, &mut leftovers) {
            drop(Leftover(leftovers));
            return rc;
        }
    }
    let _leftovers = Leftover(leftovers);
    let caller_path = environment.value("PATH").unwrap_or_default();
    if toolchain::pin(&pin, request.flags.like_ci, &mut environment, &root).is_err() {
        return 1;
    }
    let _lock = match Lock::take(&root) {
        Ok(lock) => lock,
        Err(text) => return refuse(1, &text),
    };
    let folder = match guard::snapshot_folder(&environment, &root) {
        Ok(folder) => folder,
        Err(text) => return refuse(1, &text),
    };
    guard::sweep(&folder, "snap.");
    let start = folder.join(format!("snap.{}", std::process::id()));
    let end = folder.join(format!("snap.{}.end", std::process::id()));
    // The step outputs: in the run folder (TMPDIR of a local run), in CI under TMPDIR or RUNNER_TEMP of the runner.
    let base = environment
        .non_empty("TMPDIR")
        .or_else(|| environment.non_empty("RUNNER_TEMP"))
        .map_or_else(std::env::temp_dir, PathBuf::from);
    let work = base.join(unique("gates-list"));
    let _snapshots = Leftover(vec![start.clone(), end.clone(), work.clone()]);
    if let Err(text) = guard::snapshot(&environment, &scripts, &root, &start) {
        return refuse(1, &text);
    }
    if let Err(e) = fs::create_dir_all(&work) {
        return refuse(1, &format!("gates FAILED: {}: {e}", work.display()));
    }
    environment.set("finding_work", work.display().to_string());
    let library = match lock_mode(
        &mut environment,
        &scripts,
        &root,
        request.flags.library_demanded,
    ) {
        Ok(library) => library,
        Err(rc) => return rc,
    };
    let lock_made = library && !root.join("Cargo.lock").exists();
    let rustc = environment
        .capture("rustc", &["--version"], &root)
        .stdout
        .trim()
        .to_string();
    println!("gates: rustc {rustc}");
    let given = Given {
        root: root.clone(),
        scripts,
        flags: request.flags,
        library,
        caller_path,
        snapshot_start: start,
        snapshot_end: end,
    };
    let subject = match facts::read(&environment, given) {
        Ok(subject) => subject,
        Err((rc, text)) => return refuse(rc, &text),
    };
    let execution = Execution {
        root: &root,
        environment: &environment,
        library,
        timeout: request.timeout,
        echo: true,
    };
    let mut runner = Runner {
        execution,
        work: &work,
        collected: Collected::default(),
    };
    runner.walk(&plan(&subject), &subject);
    if lock_made {
        let _ = fs::remove_file(root.join("Cargo.lock"));
    }
    closing::finish(&mut runner, &subject, &rustc)
}
