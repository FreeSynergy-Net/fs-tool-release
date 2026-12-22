//! Pattern: Facade (module data mode: a sheet module is a folder with a root `commands.toml` and NO `Cargo.toml`; its `catalog/commands.json` is generated at package time and never committed, stop rule 3).

use crate::module_commands::emit_with;
use fs_types::describe::PublishedKinds;
use std::path::Path;

const SOURCE: &str = "commands.toml";
const COPY: &str = "catalog/commands.json";

/// Whether the folder is a sheet module: a root `commands.toml` and no root `Cargo.toml` (no crate around data).
#[must_use]
pub fn is_sheet(folder: &Path) -> bool {
    folder.join(SOURCE).is_file() && !folder.join("Cargo.toml").exists()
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
