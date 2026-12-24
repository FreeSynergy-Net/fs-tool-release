//! Pattern: Adapter (one field of a kind: the row a person writes in `commands.toml` or the object of `catalog/commands.json` <-> the `FieldDescription` of fs-types; nothing about a field is decided here, the narrowing rules live in the field object).
//!
//! The words are those of `FieldDescription`; the basic type is spelled by `BasicType::word`/`from_word` of fs-types, so there is no second word list. A default (optional, single, editable, no label) is not written.

use fs_types::{BasicType, CheckedName as _, DimensionName, FieldDescription};
use serde_json::{Map, Value as Json};
use toml::{Table, Value};

pub(crate) fn flag(row: &Table, key: &str) -> bool {
    row.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn text<'a>(row: &'a Table, key: &str) -> Option<&'a str> {
    row.get(key).and_then(Value::as_str)
}

/// The field a row says (its words were checked by the table of known words).
///
/// # Errors
/// A text when the basic type is no word of fs-types.
pub(crate) fn field_of_row(row: &Table) -> Result<FieldDescription, String> {
    let name = text(row, "name").unwrap_or_default();
    let basic = text(row, "basic")
        .and_then(BasicType::from_word)
        .filter(|b| *b != BasicType::Unknown)
        .ok_or_else(|| {
            format!(
                "field `{name}`: `basic` is no basic type ({})",
                text(row, "basic").unwrap_or("missing")
            )
        })?;
    let mut field = FieldDescription::new(name, basic);
    if flag(row, "required") {
        field = field.required();
    }
    if flag(row, "multiple") {
        field = field.multiple();
    }
    if flag(row, "read_only") {
        field = field.read_only();
    }
    if let Some(label) = text(row, "label") {
        field = field.label(label);
    }
    if let Some(target) = text(row, "target") {
        field = field.target(target);
    }
    if let Some(dimension) = text(row, "dimension") {
        if basic != BasicType::Measure {
            return Err(format!(
                "field `{name}`: `dimension` belongs to a `measure` only"
            ));
        }
        let dimension = DimensionName::parse(dimension)
            .map_err(|e| format!("field `{name}`: `dimension` is no dimension name ({e})"))?;
        field = field.dimension(dimension);
    }
    if let Some(keys) = row.get("choices").and_then(Value::as_array) {
        let keys: Vec<&str> = keys.iter().filter_map(Value::as_str).collect();
        field = field.choices(&keys);
    }
    Ok(field)
}

/// The object a field becomes in `catalog/commands.json`: the same words as the row, defaults left out.
pub(crate) fn field_json(field: &FieldDescription) -> Json {
    let mut o = Map::new();
    o.insert("name".into(), field.name.as_str().into());
    o.insert("basic".into(), field.basic.word().into());
    for (key, on) in [
        ("required", field.required),
        ("multiple", field.multiple),
        ("read_only", field.read_only),
    ] {
        if on {
            o.insert(key.into(), true.into());
        }
    }
    for (key, value) in [("label", &field.label), ("target", &field.target)] {
        if !value.is_empty() {
            o.insert(key.into(), value.as_str().into());
        }
    }
    if let Some(dimension) = &field.dimension {
        o.insert("dimension".into(), dimension.as_str().into());
    }
    if !field.choices.is_empty() {
        o.insert("choices".into(), field.choices.clone().into());
    }
    Json::Object(o)
}

/// A field read back from the object of a published catalog.
///
/// # Errors
/// A text when the object is not a field.
pub(crate) fn field_of_json(object: &Json) -> Result<FieldDescription, String> {
    let row: Table = serde_json::from_value(object.clone()).map_err(|e| e.to_string())?;
    field_of_row(&row)
}

/// The ceiling `max_parts` of the own fields of a kind row, written on the field object of `catalog/commands.json` (the host reads it there, `fs-object-host` Limits). It is no key
/// of `FieldDescription` (fs-types), so it travels beside it, like `owned` and `stamped`; it belongs to an `owned` reference field only.
///
/// # Errors
/// A text when `max_parts` stands on a field that is not an owned reference.
pub(crate) fn put_max_parts(row: &Table, fields: &mut [Json]) -> Result<(), String> {
    let own = row
        .get("field")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table);
    for f in own {
        let Some(max) = f.get("max_parts").and_then(Value::as_integer) else {
            continue;
        };
        let name = text(f, "name").unwrap_or_default();
        if !(flag(f, "owned") && text(f, "basic") == Some("reference")) {
            return Err(format!(
                "field `{name}`: `max_parts` belongs to an owned reference field (`owned = true`) only"
            ));
        }
        if let Some(o) = fields.iter_mut().find(|o| o["name"] == name) {
            o["max_parts"] = max.into();
        }
    }
    Ok(())
}
