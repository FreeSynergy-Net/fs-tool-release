//! Pattern: Adapter (the declaration a person writes, `commands.toml`, becomes the ONE installed copy `catalog/commands.json`; every field is a row of a table, not a branch).
//!
//! Order OM-4c-4: the source lies in the module folder OUTSIDE `catalog/`; `catalog/commands.json` is generated, never written by hand beside it (two sources are refused) and never derived
//! from the handlers. The JSON is what `fs_module::read_commands` reads, with `object`, `activity`, `human_only` and `seat_only`. `version` is the version of the package (from the `Cargo.toml` of the folder),
//! so it is not typed twice; `contract_version` is written by the person. The reader is tolerant (a wrong or unknown word is read as missing), so the emitter is strict: a mistyped
//! `human_only` must not open a door. The contract offers no list of the fields it knows, so that list stands here (the top-level `owner` is read by the service shell of fs-kernel-rpc);
//! what the fields may hold is checked a last time by the reader of the host itself ([`fs_module::read_commands`], [`fs_module::read_kinds`]) on the finished text. A folder without `commands.toml` keeps its hand-written JSON.

use crate::emit::dirstore::DirStore;
use crate::emit::write::Store;
use crate::module_commands_fields::{
    excludes, kinds_known, known, rows, COMMAND, COMMAND_EXCLUDES, PARAM, TOP,
};
use crate::package_module::read_plain;
use fs_module::{read_commands, read_kinds, CommandKind};
use fs_types::describe::{BaseKinds, PublishedKinds};
use std::collections::BTreeSet;
use std::path::Path;
use toml::{Table, Value};

/// The source a person writes, in the module folder.
pub const SOURCE: &str = "commands.toml";
/// The generated installed copy, below the module folder.
pub const COPY: &str = "catalog/commands.json";
/// The top-level word of a generated copy: a JSON without it was written by hand.
const MARK: (&str, &str) = (
    "generated",
    "by `fs-blueprint commands` from commands.toml: do not edit",
);

/// The version of the catalog shape the typed reader knows (`CatalogVersion::current()` of `fs-module`, interfaces 0.9.0); one place, so a new shape is one edit here until the released `fs-kernel-module` offers it.
const CATALOG_VERSION: &str = "1.0.0";

/// The finished text as the host reads it: its reader refuses nothing, and every `object` of a kind can name a whole.
fn host_reads(json: &str) -> Result<(), String> {
    read_commands(json, |_| CommandKind::default()).map_err(|e| e.to_string())?;
    for kind in read_kinds(json).map_err(|e| e.to_string())? {
        kind.value_kind()
            .map_err(|e| format!("kind `{}`: `object`: {e:?}", kind.kind))?;
    }
    Ok(())
}

/// The text of `catalog/commands.json` for the source `toml_text` of a package of `package_version`.
///
/// # Errors
/// A text when the source is no TOML, a field is unknown, missing or of the wrong form (`object` and `activity` are required for every command), or a key stands twice.
pub fn emit(toml_text: &str, package_version: &str) -> Result<String, String> {
    emit_with(toml_text, package_version, &BaseKinds)
}

/// [`emit`] with the kinds published elsewhere (`published`): the parents of a `[[kinds]]` row that says `extends` are looked up there when the file does not hold them. A refused rule of the module sheet (unknown parent, cycle, disagreeing parents, widening) is an error here.
///
/// # Errors
/// As [`emit`], and the refusals of the sheet rules.
pub fn emit_with(
    toml_text: &str,
    package_version: &str,
    published: &dyn PublishedKinds,
) -> Result<String, String> {
    let at = |m: String| format!("{SOURCE}: {m}");
    let mut doc: Table = toml::from_str(toml_text).map_err(|e| at(e.to_string()))?;
    crate::module_commands_header::take(&mut doc).map_err(at)?;
    known(&doc, TOP, "top level").map_err(at)?;
    let mut keys = BTreeSet::new();
    for c in rows(&doc, "commands") {
        let key = c
            .get("capability")
            .and_then(Value::as_str)
            .unwrap_or("(no capability)");
        let here = format!("command `{key}`");
        known(c, COMMAND, &here).map_err(at)?;
        excludes(c, COMMAND_EXCLUDES, &here).map_err(at)?;
        for p in rows(c, "params") {
            known(p, PARAM, &format!("{here}, a parameter")).map_err(at)?;
        }
        if !keys.insert(key) {
            return Err(at(format!("{here} is declared twice")));
        }
    }
    kinds_known(&doc).map_err(at)?;
    crate::module_projections::shape(&doc).map_err(at)?;
    crate::module_projections::words_declared(&doc).map_err(at)?;
    crate::module_vault::declared(&doc).map_err(|p| at(p.to_string()))?;
    let mut json = serde_json::to_value(&doc).map_err(|e| at(e.to_string()))?;
    // the pins are build-time data: the published catalog never carries them
    json.as_object_mut().map(|o| o.remove("parents"));
    // the sheet header is for the readers of the sheet: the published catalog does not carry it
    json.as_object_mut()
        .map(|o| (o.remove("format"), o.remove("role")));
    crate::module_kinds::resolve_into(&mut json, &doc, published).map_err(at)?;
    crate::module_history_base::check(&doc, &json).map_err(at)?;
    crate::module_projections::against_kinds(&json).map_err(at)?;
    json[MARK.0] = MARK.1.into();
    json["version"] = package_version.into();
    // the version of the SHAPE of the catalog file (typed catalog reader, fs-module `CatalogVersion`): the tool writes it, the sheet author never does
    json["catalog_version"] = CATALOG_VERSION.into();
    let mut out = serde_json::to_string_pretty(&json).map_err(|e| at(e.to_string()))?;
    out.push('\n');
    host_reads(&out).map_err(at)?;
    Ok(out)
}

/// The version of the package of a module folder: `[workspace.package]` or `[package]` of its `Cargo.toml`; `given` only for a folder without one.
///
/// # Errors
/// A text when there is no `Cargo.toml` and nothing is given, or the `Cargo.toml` names no version.
pub fn package_version(folder: &Path, given: Option<&str>) -> Result<String, String> {
    let file = folder.join("Cargo.toml");
    if !file.exists() {
        return given.map(str::to_owned).ok_or_else(|| {
            format!(
                "{}: no Cargo.toml: say the version with --pkg-version",
                folder.display()
            )
        });
    }
    let bytes = read_plain(&file)?;
    let doc: Table = std::str::from_utf8(&bytes)
        .map_err(|e| e.to_string())
        .and_then(|t| toml::from_str(t).map_err(|e| e.to_string()))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let workspace = doc.get("workspace").and_then(|w| w.get("package"));
    let version = [workspace, doc.get("package")]
        .into_iter()
        .flatten()
        .find_map(|p| p.get("version").and_then(Value::as_str))
        .map(str::to_owned);
    version.ok_or_else(|| format!("{}: names no version", file.display()))
}

/// What stands in `folder`: the source (if any) and the copy (if any), both as plain files; line ends of a Windows checkout count as `\n`.
fn found(folder: &Path) -> Result<(Option<String>, Option<String>), String> {
    let read = |name: &str| -> Result<Option<String>, String> {
        let file = folder.join(name);
        if std::fs::symlink_metadata(&file).is_err() {
            return Ok(None);
        }
        String::from_utf8(read_plain(&file)?)
            .map(|t| Some(t.replace("\r\n", "\n")))
            .map_err(|e| format!("{}: {e}", file.display()))
    };
    if folder.join("catalog").join(SOURCE).exists() {
        return Err(format!(
            "catalog/{SOURCE}: the source stands outside catalog/"
        ));
    }
    Ok((read(SOURCE)?, read(COPY)?))
}

fn by_hand(copy: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(copy).map_or(true, |v| v[MARK.0] != MARK.1)
}

/// The check of a module folder: with a `commands.toml` the copy is exactly what the source generates (same keys, same facts, the package version); without one there is no generated copy.
/// `given` as in [`package_version`].
///
/// # Errors
/// A text that says which of the two is wrong.
pub fn check(folder: &Path, given: Option<&str>) -> Result<(), String> {
    check_with(folder, given, &BaseKinds)
}

/// [`check`] with the kinds published elsewhere, as [`emit_with`].
///
/// # Errors
/// As [`check`].
pub fn check_with(
    folder: &Path,
    given: Option<&str>,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    let (source, copy) = found(folder)?;
    let Some(source) = source else {
        return match copy {
            Some(c) if !by_hand(&c) => Err(format!(
                "{COPY} is generated, but its source {SOURCE} is missing"
            )),
            _ => Ok(()),
        };
    };
    let want = emit_with(&source, &package_version(folder, given)?, published)?;
    match copy {
        Some(c) if c == want => Ok(()),
        Some(c) if by_hand(&c) => Err(format!("{COPY} is written by hand beside {SOURCE}: two sources; remove it and run `fs-blueprint commands`")),
        Some(_) => Err(format!("{COPY} is not what {SOURCE} generates (keys, facts or version differ): run `fs-blueprint commands`")),
        None => Err(format!("{COPY} is missing: run `fs-blueprint commands`")),
    }
}

/// Writes the copy of a module folder (atomic); a hand-written copy is never overwritten.
///
/// # Errors
/// A text when there is no source, the source is refused, a hand-written copy stands beside it, or the file cannot be written.
pub fn write(folder: &Path, given: Option<&str>) -> Result<(), String> {
    write_with(folder, given, &BaseKinds)
}

/// [`write`] with the kinds published elsewhere, as [`emit_with`].
///
/// # Errors
/// As [`write`].
pub fn write_with(
    folder: &Path,
    given: Option<&str>,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    let (source, copy) = found(folder)?;
    let source = source.ok_or_else(|| format!("{}: no {SOURCE}", folder.display()))?;
    if copy.is_some_and(|c| by_hand(&c)) {
        return Err(format!(
            "{COPY} is written by hand beside {SOURCE}: two sources; remove it first"
        ));
    }
    let want = emit_with(&source, &package_version(folder, given)?, published)?;
    DirStore::new(folder)
        .put_all(&[(COPY, want.as_str())])
        .map_err(|p| format!("cannot write {p}"))
}
