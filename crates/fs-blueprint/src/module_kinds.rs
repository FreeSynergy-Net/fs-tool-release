//! Pattern: Template Method + Adapter (the build-time half of the module sheet, cut module-sheet D1/D4/D5/D6: the `[[kinds]]` rows that say `extends` or `field` become `KindSheet`s of fs-types, ONE batch goes through `TypeRegistry::resolve`, and the resolved kinds are written back into the generated JSON).
//!
//! There is no resolver here (N1, one resolver): the order of parents, the conflict rules and the narrowing rules all live in fs-types. A problem of the rules (unknown parent, cycle, disagreeing parents, widening) is an error of the emit, so it is a build error and never a surprise at run time (D5). The JSON carries the RESOLVED fields next to `extends` (N2, D7): a reader that ignores `extends` still sees every field. A kind without `extends` and without `field` is written exactly as before.

use crate::module_commands_fields::rows;
use crate::module_kinds_fields::{field_json, field_of_row, flag};
use fs_types::describe::{KindSheet, PublishedKinds, TypeRegistry};
use fs_types::{CheckedName, KindName, TypeDescription};
use serde_json::Value as Json;
use toml::{Table, Value};

/// The words of a kind row that only the sheet knows: they are replaced by the resolved ones in the JSON.
const SHEET_ONLY: &[&str] = &["field"];

fn says_sheet(kind: &Table) -> bool {
    kind.contains_key("extends") || kind.contains_key("field")
}

/// Every kind row says what an AI actor may do with its objects: the row's own `ai_access` (`no`, `read`, `write`, checked by the field list) or the default `no`.
fn default_ai_access(json: &mut Json) {
    if let Some(kinds) = json.get_mut("kinds").and_then(|k| k.as_array_mut()) {
        for kind in kinds.iter_mut().filter_map(|k| k.as_object_mut()) {
            kind.entry("ai_access").or_insert_with(|| "no".into());
        }
    }
}

fn text<'a>(t: &'a Table, key: &str) -> Option<&'a str> {
    t.get(key).and_then(Value::as_str)
}

/// The sheet one row says. `standard` and `label` are the words of the row; the module's `contract` and the lower-cased kind name stand in when the row does not say them.
fn sheet_of(row: &Table, module: &str, contract: &str) -> Result<KindSheet, String> {
    let key = text(row, "kind").unwrap_or_default();
    let object = text(row, "object").ok_or_else(|| {
        format!("kind `{key}`: `extends` and `field` need `object` (the name of the kind, `Event`, never the key)")
    })?;
    let label = text(row, "label").map_or_else(|| object.to_ascii_lowercase(), str::to_owned);
    let mut own = TypeDescription::new(
        object,
        module,
        text(row, "standard").unwrap_or(contract),
        &label,
    );
    for field in rows(row, "field") {
        own = own.field(field_of_row(field).map_err(|m| format!("kind `{key}`: {m}"))?);
    }
    let mut sheet = KindSheet::new(own).map_err(|p| format!("kind `{key}`: {p}"))?;
    let parents = row.get("extends").and_then(Value::as_array);
    for parent in parents.into_iter().flatten().filter_map(Value::as_str) {
        let parent = KindName::parse(parent).map_err(|_| {
            format!("kind `{key}`: `extends` names `{parent}`, which is no kind name")
        })?;
        sheet = sheet.extends(parent);
    }
    Ok(sheet)
}

/// The fields of `row` that own their parts, the ones inherited through `extends` first (a parent of this sheet is read by its `object`
/// name; a parent from another package is read by the host from that package's own catalog entry). Only a `reference` field owns parts.
///
/// # Errors
/// A text naming the kind and the field when `owned` stands on a field that is no reference.
fn owned_parts(doc: &Table, row: &Table, walked: &mut Vec<String>) -> Result<Vec<String>, String> {
    let key = text(row, "kind").unwrap_or_default();
    if walked.iter().any(|k| k == key) {
        return Ok(Vec::new());
    }
    walked.push(key.to_owned());
    let mut owned = Vec::new();
    let parents = row.get("extends").and_then(Value::as_array);
    for parent in parents.into_iter().flatten().filter_map(Value::as_str) {
        if let Some(up) = rows(doc, "kinds").find(|r| text(r, "object") == Some(parent)) {
            for name in owned_parts(doc, up, walked)? {
                if !owned.contains(&name) {
                    owned.push(name);
                }
            }
        }
    }
    for field in rows(row, "field").filter(|f| flag(f, "owned")) {
        let name = text(field, "name").unwrap_or_default();
        if text(field, "basic") != Some("reference") {
            return Err(format!(
                "kind `{key}`: field `{name}` is `owned` but is no `reference` field (only a reference owns parts)"
            ));
        }
        if !owned.iter().any(|o| o == name) {
            owned.push(name.to_owned());
        }
    }
    Ok(owned)
}

/// Whether `name` is a kind that holds no secret (`Repository`, `Platform`) or has one among its ancestors, the whole chain: a parent of the same batch is read from `registry`, a parent from another package from `published` (a published kind is resolved, its own parents are listed in it).
///
/// # Errors
/// Fail closed: a parent that cannot be found, or a chain deeper than 64, is an error and never "not a repository kind" (the resolver refuses both first; this holds if it ever did not).
fn is_no_secret_kind(
    name: &str,
    registry: &TypeRegistry,
    published: &dyn PublishedKinds,
    depth: usize,
) -> Result<bool, String> {
    if crate::module_commands_gives::NO_SECRET_KINDS.contains(&name) {
        return Ok(true);
    }
    if depth >= 64 {
        return Err(format!(
            "kind `{name}`: the chain of `extends` is deeper than 64"
        ));
    }
    let found = registry
        .get(name)
        .or_else(|| KindName::parse(name).ok().and_then(|k| published.kind(&k)));
    let Some(found) = found else {
        return Err(format!(
            "kind `{name}`: the parent is not found, so it cannot be checked for a secret field"
        ));
    };
    for parent in found.parents() {
        if is_no_secret_kind(parent.as_str(), registry, published, depth + 1)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// F1/F7: a kind that is, or descends from, `Repository` or `Platform` has no field of basic type `secret`, own or inherited (the resolved `fields` hold both).
fn no_secret_field(
    kind: &KindName,
    done: &TypeDescription,
    row: &Table,
    registry: &TypeRegistry,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    let by_object = text(row, "object")
        .is_some_and(|o| crate::module_commands_gives::NO_SECRET_KINDS.contains(&o));
    if !by_object && !is_no_secret_kind(kind.as_str(), registry, published, 0)? {
        return Ok(());
    }
    match done.fields.iter().find(|f| f.basic.word() == "secret") {
        Some(f) => Err(format!(
            "kind `{}`: field `{}` is a `secret`; a repository or platform record, or a kind that extends one, holds none (cut repository-kinds F1/F7)",
            text(row, "kind").unwrap_or_default(),
            f.name
        )),
        None => Ok(()),
    }
}

/// Resolves every sheet row of `doc` in one batch against `published` and writes the result into `json` (`kinds[i]`: `extends`, `fields`, `standard`, `label`; the own `field` rows are gone).
///
/// # Errors
/// A text naming the kind and the problem: a row that cannot be a sheet, or a refusal of `TypeRegistry::resolve`.
pub(crate) fn resolve_into(
    json: &mut Json,
    doc: &Table,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    default_ai_access(json);
    let module = text(doc, "module").unwrap_or_default();
    let contract = text(doc, "contract").unwrap_or_default();
    let mut at = Vec::new();
    let mut sheets = Vec::new();
    for (i, row) in rows(doc, "kinds")
        .enumerate()
        .filter(|(_, r)| says_sheet(r))
    {
        sheets.push(sheet_of(row, module, contract)?);
        at.push((i, sheets[sheets.len() - 1].kind().clone()));
    }
    let mut registry = TypeRegistry::new();
    let published = crate::module_history_base::WithHistoryBase::new(published);
    registry
        .resolve(sheets, &published)
        .map_err(|p| format!("kinds: {p} ({})", p.code()))?;
    for (i, kind) in at {
        let done = registry
            .get(kind.as_str())
            .ok_or("a resolved kind is missing")?;
        let Some(entry) = json["kinds"][i].as_object_mut() else {
            return Err("kinds: the JSON lost a kind".into());
        };
        for word in SHEET_ONLY {
            entry.remove(*word);
        }
        let row = rows(doc, "kinds").nth(i).ok_or("a kind row is missing")?;
        let owned = owned_parts(doc, row, &mut Vec::new())?;
        if !owned.is_empty() {
            let owned: Vec<&str> = owned.iter().map(String::as_str).collect();
            entry.insert("owned".into(), owned.into());
        }
        no_secret_field(&kind, done, row, &registry, &published)?;
        entry.insert("standard".into(), done.standard.as_str().into());
        entry.insert("label".into(), done.label.as_str().into());
        let parents: Vec<&str> = done.parents().iter().map(CheckedName::as_str).collect();
        entry.insert("extends".into(), parents.into());
        entry.insert(
            "fields".into(),
            done.fields.iter().map(field_json).collect(),
        );
    }
    Ok(())
}
