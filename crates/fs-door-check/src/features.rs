//! A test-only feature (`configs/doors/features.toml`) is switched on only by `[dev-dependencies]`.
//!
//! Pattern: Specification - "may this declaration of the repo switch a listed feature on?", asked of `[workspace.dependencies]`, of every
//! normal, build and target dependency and of `default` of every workspace package. What cannot be read is an error, never green.

use std::path::Path;

use cargo_metadata::{DependencyKind, Metadata};
use toml::{Table, Value};

use crate::guarded::Guarded;
use crate::{clippy, Options, Report};

/// Judges the manifests of the whole workspace (never narrowed by `-p`).
///
/// # Errors
/// The list, the root manifest or `cargo metadata` could not be read.
pub fn features(options: &Options) -> Result<Report, String> {
    let mut guarded = Guarded::read(&options.conf.join("features.toml"))?;
    let meta = clippy::metadata(options)?;
    let mut report = Report::default();
    let (red, notes) = guarded.stale(&meta.workspace_packages());
    for line in red {
        report.fail(&line);
    }
    report.lines.extend(notes);
    guarded.grow(&meta.packages);
    members(&meta, &guarded, &mut report);
    workspace_table(meta.workspace_root.as_std_path(), &guarded, &mut report)?;
    let red = report.red;
    report
        .lines
        .push(format!("doors: test-only features, {red} red"));
    Ok(report)
}

fn members(meta: &Metadata, guarded: &Guarded, report: &mut Report) {
    for package in meta.workspace_packages() {
        for dependency in &package.dependencies {
            if dependency.kind == DependencyKind::Development {
                continue;
            }
            let Some(feature) = guarded.declared(dependency) else {
                continue;
            };
            let kind = match dependency.kind {
                DependencyKind::Build => "build-dependencies",
                _ => "dependencies",
            };
            let table = match &dependency.target {
                Some(target) => format!("target.'{target}'.{kind}"),
                None => kind.to_owned(),
            };
            report.fail(&format!(
                "package {}: [{table}] switches on the test-only feature {}/{feature}; only [dev-dependencies] may",
                package.name, dependency.name
            ));
        }
        if guarded.requested(&package.name, [], true).is_some() {
            report.fail(&format!(
                "package {}: `default` reaches a test-only feature",
                package.name
            ));
        }
    }
}

/// `[workspace.dependencies]` is not in `cargo metadata` (an unused entry is nowhere else), so the root manifest is read.
fn workspace_table(root: &Path, guarded: &Guarded, report: &mut Report) -> Result<(), String> {
    let path = root.join("Cargo.toml");
    let unreadable = |what: &str| format!("{}: {what}", path.display());
    let text = std::fs::read_to_string(&path).map_err(|e| unreadable(&e.to_string()))?;
    let manifest: Table = toml::from_str(&text).map_err(|e| unreadable(&e.to_string()))?;
    let Some(entries) = manifest
        .get("workspace")
        .and_then(|w| w.get("dependencies"))
    else {
        return Ok(());
    };
    let entries = entries
        .as_table()
        .ok_or_else(|| unreadable("workspace.dependencies is not a table"))?;
    for (key, entry) in entries {
        let package = entry.get("package").and_then(Value::as_str).unwrap_or(key);
        let listed = match entry.get("features") {
            None => Vec::new(),
            Some(list) => list
                .as_array()
                .and_then(|a| a.iter().map(Value::as_str).collect::<Option<Vec<_>>>())
                .ok_or_else(|| unreadable("features is not a list of names"))?,
        };
        let default_on = entry
            .get("default-features")
            .or_else(|| entry.get("default_features"))
            .and_then(Value::as_bool)
            != Some(false);
        if let Some(feature) = guarded.requested(package, listed, default_on) {
            report.fail(&format!(
                "[workspace.dependencies] {key} switches on the test-only feature {package}/{feature}; only [dev-dependencies] of a package may"
            ));
        }
    }
    Ok(())
}
