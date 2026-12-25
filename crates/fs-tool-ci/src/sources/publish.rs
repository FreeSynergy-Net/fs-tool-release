//! Pattern: Specification (gate 4: every publishable package of the workspace names the registry `freesynergy` and no other: `publish = ["freesynergy"]`; the packages are read from `cargo metadata --no-deps`).
//!
//! Cause: without the field cargo builds no local overlay for `cargo package -p a -p b` ("no matching package named `a` found"), so fs-components v0.1.1 failed only at the TAG (fs-crates run 46664472510).
//! `publish = false` (metadata: `[]`) is not publishable and not asked for; no field (metadata: `null`, any registry) and any other registry (`["crates-io"]`) are red.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::model::{Finding, Gate};

/// The registry every publishable package of a library must name.
pub(crate) const REGISTRY_NAME: &str = "freesynergy";

/// Findings of gate 4 for the workspace at `dir`. A `cargo metadata` that cannot be run or read is ONE finding (red), never "no packages".
pub(crate) fn check_publish(dir: &Path) -> Vec<Finding> {
    if is_sheet_module(dir) {
        return Vec::new();
    }
    let out = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(dir)
        .output();
    match out {
        Ok(o) if o.status.success() => findings_of(&String::from_utf8_lossy(&o.stdout), dir),
        Ok(o) => vec![unreadable(&format!(
            "`cargo metadata` failed ({}): {}",
            o.status,
            String::from_utf8_lossy(&o.stderr).trim()
        ))],
        Err(e) => vec![unreadable(&format!(
            "`cargo metadata` cannot be started: {e}"
        ))],
    }
}

/// A sheet module is a folder with a root `commands.toml`, a `metainfo.xml` and NO `Cargo.toml` anywhere in the tree (`target/` and `.git/` are not looked at): it has
/// no package at all, so there is no `publish` field to ask for (`cargo metadata` has no manifest to read there: fs-module-movie v0.1.0 made the fs-crates index run red).
/// A crate below the root keeps the folder under the gate (a nested crate with no or a foreign `publish` was red before and stays red).
fn is_sheet_module(dir: &Path) -> bool {
    dir.join("commands.toml").is_file()
        && dir.join("metainfo.xml").is_file()
        && !has_manifest_below(dir)
}

/// Whether a `Cargo.toml` is anywhere in `dir` (an unreadable folder counts as yes: the gate then keeps its old, stricter behaviour).
fn has_manifest_below(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return true;
    };
    rd.flatten().any(|e| {
        let p = e.path();
        let name = e.file_name();
        if p.is_dir() {
            name != "target" && name != ".git" && has_manifest_below(&p)
        } else {
            name == "Cargo.toml"
        }
    })
}

fn unreadable(why: &str) -> Finding {
    Finding::new(
        Gate::Publish,
        "Cargo.toml",
        format!("the packages cannot be listed, so `publish` is not checked: {why}"),
    )
}

/// Findings from the JSON text of `cargo metadata --no-deps --format-version 1` (`root` is stripped from the manifest paths).
#[must_use]
pub fn findings_of(json: &str, root: &Path) -> Vec<Finding> {
    let doc: Value = match serde_json::from_str(json) {
        Ok(d) => d,
        Err(e) => return vec![unreadable(&format!("the metadata is no JSON: {e}"))],
    };
    let Some(pkgs) = doc.get("packages").and_then(Value::as_array) else {
        return vec![unreadable("the metadata has no `packages` list")];
    };
    pkgs.iter().filter_map(|p| one(p, root)).collect()
}

fn one(pkg: &Value, root: &Path) -> Option<Finding> {
    let (Some(name), Some(manifest)) = (
        pkg.get("name").and_then(Value::as_str),
        pkg.get("manifest_path").and_then(Value::as_str),
    ) else {
        return Some(unreadable(
            "a package of the metadata has no name or manifest_path",
        ));
    };
    let rel = Path::new(manifest)
        .strip_prefix(root)
        .map_or_else(|_| manifest.to_string(), |r| r.display().to_string());
    let want = format!("publish = [\"{REGISTRY_NAME}\"]");
    match pkg.get("publish") {
        // `publish = false` is `[]`: not publishable, nothing to ask for
        Some(Value::Array(a)) if a.is_empty() => None,
        Some(Value::Array(a)) if a.len() == 1 && a[0].as_str() == Some(REGISTRY_NAME) => None,
        Some(Value::Array(a)) => Some(Finding::new(
            Gate::Publish,
            &rel,
            format!("package `{name}` has `publish = {}`: put `{want}` under [package] in {rel} (with `publish.workspace = true`: under [workspace.package] in the root Cargo.toml)", Value::Array(a.clone())),
        )),
        _ => Some(Finding::new(
            Gate::Publish,
            &rel,
            format!("package `{name}` has no `publish` field (any registry): put `{want}` under [package] in {rel} (with `publish.workspace = true`: under [workspace.package] in the root Cargo.toml); without it `cargo package -p ...` builds no local overlay (\"no matching package named `{name}` found\")"),
        )),
    }
}
