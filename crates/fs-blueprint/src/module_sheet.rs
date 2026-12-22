//! Pattern: Facade (module data mode: a sheet module is a folder with a root `commands.toml` and NO `Cargo.toml`; its `catalog/commands.json` is generated at package time and never committed, stop rule 3).

use crate::module_commands::emit_with;
use fs_types::describe::PublishedKinds;
use std::path::Path;

const SOURCE: &str = "commands.toml";
const COPY: &str = "catalog/commands.json";

/// Whether the folder is a sheet module: a root `commands.toml`, a `metainfo.xml` (the one version source) and no root `Cargo.toml` (no crate around data).
/// A folder with a `commands.toml` but no metainfo is the old kind (a copy beside it, the version given by `--pkg-version`).
#[must_use]
pub fn is_sheet(folder: &Path) -> bool {
    folder.join(SOURCE).is_file()
        && folder.join("metainfo.xml").is_file()
        && !folder.join("Cargo.toml").exists()
}

/// The one version of a sheet module: `given` (the tag), else the first `<release version="x.y.z"/>` of `metainfo.xml`. A given one that differs from the metainfo is refused: tag = metainfo = package.
///
/// # Errors
/// A text when no version is found or the two differ.
pub fn version(folder: &Path, given: Option<&str>) -> Result<String, String> {
    let file = folder.join("metainfo.xml");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let found = text
        .split("<release ")
        .nth(1)
        .and_then(|r| r.split("version=\"").nth(1))
        .and_then(|r| r.split('"').next())
        .filter(|v| crate::form::is_semver(v))
        .map(str::to_owned)
        .ok_or_else(|| format!("{}: no <release version=\"x.y.z\"/>", file.display()))?;
    match given {
        Some(g) if g != found => Err(format!(
            "{}: the version is {found}, but {g} was given: tag, metainfo and package say one version",
            file.display()
        )),
        _ => Ok(found),
    }
}

/// The `catalog/commands.json` text of a sheet module, generated from its `commands.toml` (the same function as `fs-blueprint commands`).
///
/// # Errors
/// A text when the source is unreadable or refused by the sheet rules.
pub fn generate(
    folder: &Path,
    version: &str,
    published: &dyn PublishedKinds,
) -> Result<String, String> {
    let file = folder.join(SOURCE);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    emit_with(&text, version, published)
}

/// The check of a sheet module: no committed `catalog/commands.json` (it is generated), the source is accepted, and generating twice gives the same bytes.
///
/// # Errors
/// A text naming the first finding.
pub fn check(
    folder: &Path,
    given: Option<&str>,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    if folder.join(COPY).exists() {
        return Err(format!(
            "{COPY} is committed beside {SOURCE}: a sheet module generates it at package time (stop rule 3); remove the file"
        ));
    }
    let v = version(folder, given)?;
    let first = generate(folder, &v, published)?;
    if first == generate(folder, &v, published)? {
        Ok(())
    } else {
        Err(format!(
            "{SOURCE}: two generations differ (not reproducible)"
        ))
    }
}

/// `commands FOLDER --compare PREVIOUS`: both are sheet modules (a checkout of the previous tag is the second); prints the breaking changes. rc 1 when the contract broke
/// and the new version is not allowed to break (a patch), 0 otherwise (a breaking change with a minor bump is said, not refused).
///
/// # Errors
/// A text when a folder is no sheet module or a sheet is refused.
pub fn compare(
    folder: &Path,
    previous: &Path,
    published: &dyn PublishedKinds,
    out: &mut dyn std::io::Write,
) -> Result<i32, String> {
    let gen = |f: &Path| -> Result<(String, serde_json::Value), String> {
        if !is_sheet(f) {
            return Err(format!("{}: not a sheet module", f.display()));
        }
        let v = version(f, None)?;
        let json = generate(f, &v, published)?;
        Ok((v, serde_json::from_str(&json).map_err(|e| e.to_string())?))
    };
    let ((old_v, old), (new_v, new)) = (gen(previous)?, gen(folder)?);
    let found = crate::module_sheet_compare::breaking(&old, &new);
    for f in &found {
        drop(writeln!(out, "breaking: {f}"));
    }
    if found.is_empty() {
        drop(writeln!(out, "sheet compatible: {old_v} -> {new_v}"));
        return Ok(0);
    }
    if crate::module_sheet_compare::may_break(&old_v, &new_v) {
        drop(writeln!(out, "sheet breaking, allowed by the version step {old_v} -> {new_v} (CHANGELOG needs a `Changed (behaviour):` or `Removed:` line)"));
        return Ok(0);
    }
    drop(writeln!(out, "error: breaking change in a patch release {old_v} -> {new_v}: the minor (0.y) or the major (from 1.0) must go up"));
    Ok(1)
}
