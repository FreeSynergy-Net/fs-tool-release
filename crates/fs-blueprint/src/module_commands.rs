//! Pattern: Adapter (the declaration a person writes, `commands.toml`, becomes the ONE installed copy `catalog/commands.json`; every field is a row of a table, not a branch).
//!
//! Order OM-4c-4: the source lies in the module folder OUTSIDE `catalog/`; `catalog/commands.json` is generated, never written by hand beside it (two sources are refused) and never derived
//! from the handlers. The JSON is what `fs_module::read_commands` reads, with `object`, `activity` and `human_only`. `version` is the version of the package (from the `Cargo.toml` of the folder),
//! so it is not typed twice; `contract_version` is written by the person. The reader is tolerant (a wrong or unknown word is read as missing), so the emitter is strict: a mistyped
//! `human_only` must not open a door. A folder without `commands.toml` keeps its hand-written JSON.

use crate::emit::dirstore::DirStore;
use crate::emit::write::Store;
use crate::form::is_semver;
use crate::package_module::read_plain;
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

/// One known field of a table: its name, whether it must be there, and what it may hold.
struct Field(&'static str, bool, fn(&Value) -> bool);

fn word(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn text(v: &Value) -> bool {
    v.is_str()
}
fn flag(v: &Value) -> bool {
    v.is_bool()
}
fn number(v: &Value) -> bool {
    v.is_integer() || v.as_float().is_some_and(f64::is_finite)
}
/// Anything JSON can say: no date-time, no `inf` or `nan` at any depth.
fn plain(v: &Value) -> bool {
    match v {
        Value::Datetime(_) => false,
        Value::Float(f) => f.is_finite(),
        Value::Array(a) => a.iter().all(plain),
        Value::Table(t) => t.values().all(plain),
        _ => true,
    }
}
fn tables(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(Value::is_table))
}
fn names(v: &Value) -> bool {
    let group = |g: &Value| g.as_array().is_some_and(|g| g.iter().all(word));
    v.as_array().is_some_and(|a| a.iter().all(group))
}
fn version(v: &Value) -> bool {
    v.as_str().is_some_and(is_semver)
}
fn choices(v: &Value) -> bool {
    v.as_array().is_some_and(|a| {
        a.iter().all(|c| {
            c.as_table()
                .is_some_and(|t| known(t, CHOICE, "choice").is_ok())
        })
    })
}
fn source(v: &Value) -> bool {
    v.as_table()
        .is_some_and(|t| known(t, PARAM_SOURCE, "source").is_ok())
}

const TOP: &[Field] = &[
    Field("module", true, word),
    Field("contract", true, word),
    Field("contract_version", true, version),
    Field("commands", true, tables),
    Field("scope", false, word),
    Field("form_source_level", false, plain),
    Field("requires", false, plain),
    Field("provides", false, plain),
];
const COMMAND: &[Field] = &[
    Field("capability", true, word),
    Field("object", true, word),
    Field("activity", true, word),
    Field("human_only", false, flag),
    Field("reads", false, word),
    Field("access", false, word),
    Field("call", false, text),
    Field("label", false, word),
    Field("question", false, word),
    Field("revert", false, word),
    Field("one_of", false, names),
    Field("help", false, plain),
    Field("params", false, tables),
];
const PARAM: &[Field] = &[
    Field("path", true, word),
    Field("type", false, word),
    Field("required", false, flag),
    Field("min", false, number),
    Field("max", false, number),
    Field("order", false, number),
    Field("choices", false, choices),
    Field("group", false, word),
    Field("label", false, word),
    Field("hint", false, word),
    Field("default", false, plain),
    Field("repeats", false, flag),
    Field("context", false, word),
    Field("source", false, source),
    Field("sees", false, word),
    Field("field", false, word),
];
const CHOICE: &[Field] = &[Field("value", true, text), Field("label", true, word)];
const PARAM_SOURCE: &[Field] = &[Field("form", true, word), Field("scope", false, text)];

/// Every key of `t` is a known field that holds what it may, and every required field is there.
fn known(t: &Table, fields: &[Field], at: &str) -> Result<(), String> {
    for (key, value) in t {
        let Some(Field(_, _, fits)) = fields.iter().find(|f| f.0 == key) else {
            return Err(format!("{at}: unknown field `{key}`"));
        };
        if !fits(value) {
            return Err(format!("{at}: `{key}` has the wrong form"));
        }
    }
    match fields.iter().find(|f| f.1 && !t.contains_key(f.0)) {
        Some(f) => Err(format!("{at}: `{}` is missing", f.0)),
        None => Ok(()),
    }
}

fn rows<'a>(t: &'a Table, key: &str) -> impl Iterator<Item = &'a Table> {
    let list = t.get(key).and_then(Value::as_array);
    list.into_iter().flatten().filter_map(Value::as_table)
}

/// The text of `catalog/commands.json` for the source `toml_text` of a package of `package_version`.
///
/// # Errors
/// A text when the source is no TOML, a field is unknown, missing or of the wrong form (`object` and `activity` are required for every command), or a key stands twice.
pub fn emit(toml_text: &str, package_version: &str) -> Result<String, String> {
    let at = |m: String| format!("{SOURCE}: {m}");
    let doc: Table = toml::from_str(toml_text).map_err(|e| at(e.to_string()))?;
    known(&doc, TOP, "top level").map_err(at)?;
    let mut keys = BTreeSet::new();
    for c in rows(&doc, "commands") {
        let key = c
            .get("capability")
            .and_then(Value::as_str)
            .unwrap_or("(no capability)");
        let here = format!("command `{key}`");
        known(c, COMMAND, &here).map_err(at)?;
        for p in rows(c, "params") {
            known(p, PARAM, &format!("{here}, a parameter")).map_err(at)?;
        }
        if !keys.insert(key) {
            return Err(at(format!("{here} is declared twice")));
        }
    }
    let mut json = serde_json::to_value(&doc).map_err(|e| at(e.to_string()))?;
    json[MARK.0] = MARK.1.into();
    json["version"] = package_version.into();
    let mut out = serde_json::to_string_pretty(&json).map_err(|e| at(e.to_string()))?;
    out.push('\n');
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
    let (source, copy) = found(folder)?;
    let Some(source) = source else {
        return match copy {
            Some(c) if !by_hand(&c) => Err(format!(
                "{COPY} is generated, but its source {SOURCE} is missing"
            )),
            _ => Ok(()),
        };
    };
    let want = emit(&source, &package_version(folder, given)?)?;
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
    let (source, copy) = found(folder)?;
    let source = source.ok_or_else(|| format!("{}: no {SOURCE}", folder.display()))?;
    if copy.is_some_and(|c| by_hand(&c)) {
        return Err(format!(
            "{COPY} is written by hand beside {SOURCE}: two sources; remove it first"
        ));
    }
    let want = emit(&source, &package_version(folder, given)?)?;
    DirStore::new(folder)
        .put_all(&[(COPY, want.as_str())])
        .map_err(|p| format!("cannot write {p}"))
}
