//! Pattern: Guard (a precondition in front of landing and `tag`): a module whose release caller builds a package must pack
//! BEFORE it is tagged. The same `fs-blueprint package module` the release jobs run, at the head, on a throw-away binary.

use std::fs;

use serde_norway::Value;

use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::scratch::RemoveOnDrop;
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};
use fs_tool_sys::sys::Cmd;

const CALLER: &str = ".github/workflows/release.yml";

/// A repo without a module release caller passes; a module has to pack at the head.
pub struct PackageProbe;

impl Step for PackageProbe {
    fn meta(&self) -> Meta {
        Meta {
            name: "package-probe",
            risk: Risk::View,
            reach: Reach::Local,
            preview: "A module of {{repo}} is packed from the head with a dummy binary; nothing is published.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        check(f)
    }
}

/// What the release caller at the head says about a module release.
struct Caller {
    /// The host module name.
    name: String,
    /// Whether the caller builds a Windows MSI (`windows-targets` is not empty).
    windows: bool,
    /// The full commit of the tool the caller pins (`uses: .../fs-tool-release/...@<40 hex>`), if it names one.
    pin: Option<String>,
}

/// The module release of the caller at the head, when it releases `kind: module`.
fn module_caller(caller: &str) -> Result<Option<Caller>, String> {
    let doc: Value = serde_norway::from_str(caller).map_err(|e| format!("{CALLER}: {e}"))?;
    let Some(jobs) = doc.get("jobs").and_then(Value::as_mapping) else {
        return Ok(None);
    };
    for job in jobs.values() {
        let with = job.get("with");
        let word = |key| with.and_then(|w| w.get(key)).and_then(Value::as_str);
        if word("kind") == Some("module") {
            // the central workflow's default of `windows-targets` is `x86_64`; an explicit empty word switches Windows off
            let windows = word("windows-targets").is_none_or(|t| !t.trim().is_empty());
            let pin = job
                .get("uses")
                .and_then(Value::as_str)
                .and_then(|u| u.split_once('@'))
                .filter(|(path, _)| path.contains("fs-tool-release"))
                .map(|(_, r)| r.trim().to_string())
                .filter(|r| r.len() == 40 && r.bytes().all(|b| b.is_ascii_hexdigit()));
            return word("name")
                .map(|n| {
                    Some(Caller {
                        name: n.to_string(),
                        windows,
                        pin,
                    })
                })
                .ok_or_else(|| format!("{CALLER}: kind module without a name"));
        }
    }
    Ok(None)
}

/// The tool repository the release jobs build `fs-blueprint` from (`cargo install --git .. --rev <pin>`).
const TOOL_GIT: &str = "https://github.com/FreeSynergy-Net/fs-tool-release";

/// The `fs-blueprint` the release job of the head will run: the one built from the PINNED tool commit of the caller (the same
/// `cargo install --git --rev --locked` the job runs, kept in `<state>/blueprint-<pin>` once built). A caller without a pin gets the
/// build of this program, else the one on `PATH` (named so in the result line: that is NOT what the release runs). Returns the program and what to say.
fn blueprint(f: &Frame, pin: Option<&str>) -> Result<(String, String), Stop> {
    let Some(pin) = pin else {
        let own = std::env::current_exe()
            .ok()
            .map(|p| p.with_file_name("fs-blueprint"))
            .filter(|p| p.is_file())
            .map_or_else(|| "fs-blueprint".to_string(), |p| p.display().to_string());
        return Ok((
            own,
            "unpinned caller: the blueprint of the chain's own build".into(),
        ));
    };
    let root = f.ctx.target.state_dir.join(format!("blueprint-{pin}"));
    let program = root.join("bin/fs-blueprint");
    if !program.is_file() {
        let built = f.ctx.runner.run(&Cmd {
            program: "cargo".into(),
            args: [
                "install",
                "--git",
                TOOL_GIT,
                "--rev",
                pin,
                "--locked",
                "--root",
                &root.display().to_string(),
                // never the default under $TMPDIR (/tmp is RAM, CLAUDE.md section 6): one shared build folder in the state folder
                "--target-dir",
                &f.ctx
                    .target
                    .state_dir
                    .join("blueprint-target")
                    .display()
                    .to_string(),
                "fs-blueprint",
            ]
            .map(str::to_string)
            .to_vec(),
            env: vec![(
                "CARGO_REGISTRIES_FREESYNERGY_INDEX".into(),
                format!("https://github.com/{}", crate::index_repo::INDEX_REPO),
            )],
            ..Cmd::default()
        });
        let ok = built.as_ref().is_ok_and(fs_tool_sys::sys::Out::ok);
        if !ok {
            let why = built.map_or_else(|e| e.to_string(), |o| o.first_error());
            return Err(Stop::red(format!(
                "the blueprint of the pinned tool commit {} cannot be built: {why}",
                short(pin)
            )));
        }
    }
    Ok((
        program.display().to_string(),
        format!("blueprint of the pinned tool {}", short(pin)),
    ))
}

/// The guard itself; `Tag` calls it too, so `step tag` alone does not go around it.
pub(super) fn check(f: &Frame) -> StepResult {
    let t = &f.ctx.target;
    // ask the tree whether the file exists: only "not there" means "no release caller"; a git failure is red, never a pass
    let unreadable = |what: String| {
        Stop::red(format!(
            "{CALLER} at {}: {what} (fail closed)",
            short(f.head)
        ))
    };
    let listed = git::raw(
        f.ctx,
        &t.repo_dir,
        &["ls-tree", "--name-only", f.head, "--", CALLER],
    )?;
    if !listed.ok() {
        return Err(unreadable(listed.first_error()));
    }
    if listed.stdout.trim().is_empty() {
        return Ok(Note::text("no release caller, nothing to pack".to_string()));
    }
    let shown = git::raw(
        f.ctx,
        &t.repo_dir,
        &["show", &format!("{}:{CALLER}", f.head)],
    )?;
    if !shown.ok() {
        return Err(unreadable(shown.first_error()));
    }
    let Some(caller) = module_caller(&shown.stdout).map_err(Stop::red)? else {
        return Ok(Note::text(
            "not a module release, nothing to pack".to_string(),
        ));
    };
    let Caller { name, windows, pin } = caller;
    let (program, used) = blueprint(f, pin.as_deref())?;
    let work = t.state_dir.join(format!("probe-{}", short(f.head)));
    let tree = work.join("tree");
    let tree_text = tree.display().to_string();
    let _ = fs::remove_dir_all(&work);
    // the folder goes away on every way out, also when a step below fails before the explicit cleanup (card N5)
    let _cleanup = RemoveOnDrop(work.clone());
    fs::create_dir_all(&work).map_err(|e| Stop::red(format!("{}: {e}", work.display())))?;
    let bin = work.join("bin");
    fs::copy("/usr/bin/true", &bin).map_err(|e| Stop::red(format!("probe binary: {e}")))?;
    git::out(f.ctx, &t.repo_dir, &["worktree", "prune"])?;
    git::out(
        f.ctx,
        &t.repo_dir,
        &["worktree", "add", "--quiet", "--detach", &tree_text, f.head],
    )?;
    // A data-mode module (module data mode: commands.toml + metainfo.xml, no Cargo.toml) packs without a binary and without an
    // architecture, at the version its metainfo.xml names (the tag's); every other module packs with a throw-away binary.
    let sheet = tree.join("commands.toml").is_file()
        && tree.join("metainfo.xml").is_file()
        && !tree.join("Cargo.toml").exists();
    let version = if sheet { t.version.as_str() } else { "0.0.0" };
    // the lines the release jobs run: the RPM (`package module`) and, when the caller builds Windows, the MSI (`package msi module`, its own place table)
    let mut lines: Vec<(&str, Vec<&str>)> = vec![("module", vec!["package", "module"])];
    if windows {
        lines.push(("msi module", vec!["package", "msi", "module"]));
    }
    let mut packed: std::io::Result<(&str, fs_tool_sys::sys::Out)> =
        Ok(("module", fs_tool_sys::sys::Out::default()));
    for (label, lead) in &lines {
        let mut args: Vec<String> = lead.iter().map(|a| (*a).to_string()).collect();
        args.extend([".", "--name", &name, "--pkg-version", version].map(str::to_string));
        if !sheet {
            args.extend(["--arch".into(), "x86_64".into()]);
            args.extend(["--binary".into(), bin.display().to_string()]);
        }
        args.extend([
            "--out".into(),
            work.join(format!("out-{}", label.replace(' ', "-")))
                .display()
                .to_string(),
        ]);
        let one = f.ctx.runner.run(&Cmd {
            program: program.clone(),
            args,
            cwd: Some(tree.clone()),
            ..Cmd::default()
        });
        let stop = one.as_ref().map_or(true, |o| !o.ok());
        packed = one.map(|o| (*label, o));
        if stop {
            break;
        }
    }
    git::out(
        f.ctx,
        &t.repo_dir,
        &["worktree", "remove", "--force", &tree_text],
    )?;
    let (failed_line, out) = packed?;
    if !out.ok() {
        return Err(Stop::red(format!(
            "module {name} does not pack ({failed_line}, {used}) at {}: {}",
            short(f.head),
            out.first_error()
        )));
    }
    Ok(Note::text(format!(
        "module {name} packs at {} ({}; {used})",
        short(f.head),
        lines.iter().map(|l| l.0).collect::<Vec<_>>().join(" + ")
    )))
}
