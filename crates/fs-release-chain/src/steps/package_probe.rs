//! Pattern: Guard (a precondition in front of landing and `tag`): a module whose release caller builds a package must pack
//! BEFORE it is tagged. The same `fs-blueprint package module` the release jobs run, at the head, on a throw-away binary.

use std::fs;
use std::path::PathBuf;

use serde_norway::Value;

use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::outcome::{Note, StepResult, Stop};
use crate::steps::{Frame, Step};
use crate::sys::Cmd;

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

/// The host module name and whether the caller builds a Windows MSI (`windows-targets` is not empty), when the caller at the head releases `kind: module`.
fn module_name(caller: &str) -> Result<Option<(String, bool)>, String> {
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
            return word("name")
                .map(|n| Some((n.to_string(), windows)))
                .ok_or_else(|| format!("{CALLER}: kind module without a name"));
        }
    }
    Ok(None)
}

/// `fs-blueprint` of the same build as this program, else the one on `PATH`.
fn blueprint() -> PathBuf {
    std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name("fs-blueprint"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "fs-blueprint".into())
}

/// The guard itself; `Tag` calls it too, so `step tag` alone does not go around it.
pub(super) fn check(f: &Frame) -> StepResult {
    let t = &f.ctx.target;
    let shown = git::raw(
        f.ctx,
        &t.repo_dir,
        &["show", &format!("{}:{CALLER}", f.head)],
    )?;
    if !shown.ok() {
        return Ok(Note::text("no release caller, nothing to pack".to_string()));
    }
    let Some((name, windows)) = module_name(&shown.stdout).map_err(Stop::red)? else {
        return Ok(Note::text(
            "not a module release, nothing to pack".to_string(),
        ));
    };
    let work = t.state_dir.join(format!("probe-{}", short(f.head)));
    let tree = work.join("tree");
    let tree_text = tree.display().to_string();
    let _ = fs::remove_dir_all(&work);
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
    let mut packed: std::io::Result<(&str, crate::sys::Out)> =
        Ok(("module", crate::sys::Out::default()));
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
            program: blueprint().display().to_string(),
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
    let _ = fs::remove_dir_all(&work);
    let (failed_line, out) = packed?;
    if !out.ok() {
        return Err(Stop::red(format!(
            "module {name} does not pack ({failed_line}) at {}: {}",
            short(f.head),
            out.first_error()
        )));
    }
    Ok(Note::text(format!(
        "module {name} packs at {} ({})",
        short(f.head),
        lines.iter().map(|l| l.0).collect::<Vec<_>>().join(" + ")
    )))
}
