//! Pattern: Adapter + Null Object (the vault part of a module's `commands.toml`, cut vault-door-V0 D3 and V0-c: `[vault] runs_with` travels through the ONE emitter of `commands.toml` into `catalog/commands.json`, and a spec text of a vault access is parsed ONCE into an `AccessKind` of fs-interfaces, never compared as a string later).
//!
//! There is no second reader and no second parser: the table is a known field of the `commands.toml` table (`module_commands_fields`), it reaches the JSON with the rest of the document, and the spec text goes through `AccessKinds::parse_spec` of fs-interfaces (`person-field`, `runner`). What this file adds is the typed edge: the words of `runs_with` are `EntryKind`s (a bad word is a build error, never a surprise at run time), and a spec that names an unknown kind, a bad name or a package that is not the module of the catalog becomes `AccessKind::none()` (fail closed, section 7a.7, no panic). The vault itself still resolves the spec against its own read of the installed catalog (review VA-M5); this edge only reads the declaration.

use fs_kernel_interfaces::vault::{AccessKind, AccessKinds, EntryKind, VaultSettings};
use fs_types::CheckedName;
use serde_json::Value as Json;
use toml::{Table, Value};

/// The key of the vault table in `commands.toml` and in `catalog/commands.json`.
const KEY: &str = "vault";
/// The key of a runner access (the only kind that has `runs_with`).
const RUNNER: &str = "runner";

/// The entry kinds a list of words names.
fn entry_kinds<'a>(words: impl Iterator<Item = &'a str>) -> Result<Vec<EntryKind>, String> {
    let mut seen = Vec::new();
    for word in words {
        let kind = EntryKind::parse(word).map_err(|p| {
            format!("vault: `runs_with` names `{word}`, which is no entry kind ({p})")
        })?;
        if seen.contains(&kind) {
            return Err(format!("vault: `runs_with` names `{word}` twice"));
        }
        seen.push(kind);
    }
    Ok(seen)
}

/// The entry kinds the `[vault]` table of a source says; empty when it has no such table.
///
/// # Errors
/// A text naming the word that is no entry kind, or that stands twice.
pub(crate) fn declared(doc: &Table) -> Result<Vec<EntryKind>, String> {
    let list = doc
        .get(KEY)
        .and_then(|v| v.get("runs_with"))
        .and_then(Value::as_array);
    entry_kinds(list.into_iter().flatten().filter_map(Value::as_str))
}

/// The entry kinds the INSTALLED `catalog/commands.json` of a module lets it run with.
///
/// # Errors
/// A text when the JSON is no JSON or a `runs_with` word is no entry kind.
pub fn runs_with(catalog: &str) -> Result<Vec<EntryKind>, String> {
    let json: Json = serde_json::from_str(catalog).map_err(|e| e.to_string())?;
    let list = json[KEY]["runs_with"].as_array();
    entry_kinds(list.into_iter().flatten().filter_map(Json::as_str))
}

/// A spec text of a vault access parsed ONCE into its kind. Unknown kind, bad name or a part that does not fit: no access (`AccessKind::none()`), never a guess.
#[must_use]
pub fn parse_access(kind: &str, package: &str, part: &str) -> AccessKind {
    AccessKinds::standard(VaultSettings::standard())
        .parse_spec(kind, package, part)
        .unwrap_or_else(|_| AccessKind::none())
}

/// [`parse_access`] for a spec about the module of `catalog` (its installed `commands.json`): a runner is resolved with the `runs_with` of THIS catalog and only when it names this module (a runner of another module, or a catalog that cannot be read, is no access). The spec never says its own `runs_with` (review VA-M5).
#[must_use]
pub fn access_in_catalog(catalog: &str, kind: &str, package: &str, part: &str) -> AccessKind {
    let access = parse_access(kind, package, part);
    if access.key() != RUNNER {
        return access;
    }
    let module = serde_json::from_str::<Json>(catalog)
        .ok()
        .and_then(|j| j["module"].as_str().map(str::to_owned));
    match (module, runs_with(catalog)) {
        (Some(m), Ok(kinds)) if access.package().is_some_and(|p| p.as_str() == m) => {
            access.resolved(kinds)
        }
        _ => AccessKind::none(),
    }
}
