//! Pattern: Template Method + Adapter (the build-time half of the module sheet, cut module-sheet D1/D4/D5/D6: the `[[kinds]]` rows that say `extends` or `field` become `KindSheet`s of fs-types, ONE batch goes through `TypeRegistry::resolve`, and the resolved kinds are written back into the generated JSON).
//!
//! There is no resolver here (N1, one resolver): the order of parents, the conflict rules and the narrowing rules all live in fs-types. A problem of the rules (unknown parent, cycle, disagreeing parents, widening) is an error of the emit, so it is a build error and never a surprise at run time (D5). The JSON carries the RESOLVED fields next to `extends` (N2, D7): a reader that ignores `extends` still sees every field. A kind without `extends` and without `field` is written exactly as before.

use crate::module_commands_fields::rows;
use crate::module_kinds_fields::{field_json, field_of_row, flag, put_max_parts};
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
        let stamps = crate::module_commands_stamped::own(row);
        if !stamps.is_empty() {
            let fields: Vec<(String, String, bool)> = done
                .fields
                .iter()
                .map(|f| (f.name.clone(), f.basic.word().to_owned(), f.multiple))
                .collect();
            crate::module_commands_stamped::check(
                text(row, "kind").unwrap_or_default(),
                &stamps,
                &fields,
            )?;
            let mut map = serde_json::Map::new();
            for (name, stamp, ..) in &stamps {
                map.insert(
                    name.clone(),
                    serde_json::to_value(stamp).map_err(|e| e.to_string())?,
                );
            }
            entry.insert("stamped".into(), Json::Object(map));
        }
        let computed = crate::module_commands_computed::own(row);
        if !computed.is_empty() {
            let fields: Vec<crate::module_commands_computed::FieldFacts> = done
                .fields
                .iter()
                .map(|f| {
                    (
                        f.name.clone(),
                        f.basic.word().to_owned(),
                        f.multiple,
                        f.read_only,
                        f.target.as_str().to_owned(),
                    )
                })
                .collect();
            let stamped: Vec<String> = stamps.iter().map(|(name, ..)| name.clone()).collect();
            crate::module_commands_computed::check(
                text(row, "kind").unwrap_or_default(),
                &computed,
                &fields,
                &stamped,
            )?;
            let map: serde_json::Map<String, Json> = computed
                .into_iter()
                .map(|(name, word)| (name, Json::String(word)))
                .collect();
            entry.insert("computed".into(), Json::Object(map));
        }
        entry.insert("standard".into(), done.standard.as_str().into());
        entry.insert("label".into(), done.label.as_str().into());
        let parents: Vec<&str> = done.parents().iter().map(CheckedName::as_str).collect();
        entry.insert("extends".into(), parents.into());
        let mut fields: Vec<Json> = done.fields.iter().map(field_json).collect();
        put_max_parts(row, &mut fields)?;
        entry.insert("fields".into(), fields.into());
    }
    Ok(())
}
