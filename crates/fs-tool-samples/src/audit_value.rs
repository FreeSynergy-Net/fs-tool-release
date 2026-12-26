//! Pattern: Adapter (a TOML value of an existing sample file becomes a [`Value`] of the make step, so ONE rule set judges both) + the
//! sentence of each fault with its fix.

use std::collections::BTreeMap;

use toml::Value as Toml;

use crate::rules::Fault;
use crate::{Sheet, SheetKind, Value};

fn scalar(value: &Toml) -> Option<Value> {
    match value {
        Toml::String(text) => Some(Value::Text(text.clone())),
        Toml::Integer(n) => Some(Value::Integer(*n)),
        Toml::Boolean(b) => Some(Value::Flag(*b)),
        Toml::Float(n) => Some(Value::Text(n.to_string())),
        Toml::Datetime(d) => Some(Value::Text(d.to_string())),
        Toml::Array(_) | Toml::Table(_) => None,
    }
}

fn scalars(value: &Toml) -> Option<Value> {
    match value {
        Toml::Array(all) => all
            .iter()
            .map(scalar)
            .collect::<Option<Vec<_>>>()
            .map(Value::List),
        one => scalar(one),
    }
}

/// The value of a field as the host reads it; `None`: a shape the host refuses.
#[must_use]
pub fn value_of(value: &Toml) -> Option<Value> {
    match value {
        Toml::Table(one) => match (one.len(), one.get("file")) {
            (1, Some(Toml::String(file))) => Some(Value::File(file.clone())),
            _ if one.is_empty() => None,
            _ => one
                .iter()
                .map(|(tag, text)| text.as_str().map(|t| (tag.clone(), t.to_owned())))
                .collect::<Option<BTreeMap<_, _>>>()
                .map(Value::Languages),
        },
        Toml::Array(all) if !all.is_empty() && all.iter().all(Toml::is_table) => all
            .iter()
            .map(|part| {
                part.as_table()?
                    .iter()
                    .map(|(name, v)| scalars(v).map(|v| (name.clone(), v)))
                    .collect::<Option<BTreeMap<_, _>>>()
            })
            .collect::<Option<Vec<_>>>()
            .map(Value::Parts),
        other => scalars(other),
    }
}

/// The edit distance of two names (letters inserted, removed or changed).
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut last = row.first().copied().unwrap_or_default();
        let mut next = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let left = next.last().copied().unwrap_or_default();
            let up = row.get(j + 1).copied().unwrap_or_default();
            next.push((left + 1).min(up + 1).min(last + usize::from(ca != *cb)));
            last = up;
        }
        row = next;
    }
    row.last().copied().unwrap_or_default()
}

/// The name of `names` nearest to `name` (at most two letters away, case ignored).
#[must_use]
pub fn nearest<'a>(name: &str, names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let lower = name.to_lowercase();
    names
        .map(|n| (distance(&lower, &n.to_lowercase()), n))
        .filter(|(d, _)| *d <= 2)
        .min()
        .map(|(_, n)| n)
}

fn editable(kind: &SheetKind) -> String {
    let names: Vec<String> = kind
        .fields
        .iter()
        .filter(|f| !f.read_only)
        .map(|f| format!("`{}`", f.name))
        .collect();
    names.join(", ")
}

/// The problem and the fix of `fault` on the field `name` of `kind` (with the value as written, for the fix of a language table).
#[must_use]
pub fn sentence(kind: &SheetKind, name: &str, fault: &Fault, value: &Toml) -> (String, String) {
    let basic = kind.field(name).map_or("", |f| f.basic.as_str());
    match fault {
        Fault::Unknown => {
            let problem = format!("field `{name}` is not a field of the kind `{}`", kind.key);
            let fields = kind.fields.iter().filter(|f| f.name != "id").map(|f| f.name.as_str());
            let fix = match nearest(name, fields) {
                Some(near) => format!("rename it to `{near}`"),
                None => format!("remove it; the fields of `{}` are {}", kind.key, editable(kind)),
            };
            (problem, fix)
        }
        Fault::Several => (
            format!("field `{name}` holds one value, the record gives several"),
            "keep one value (not a list)".to_owned(),
        ),
        Fault::NoChoice(choices) => (
            format!("field `{name}` has a word that is no choice of the field"),
            format!("use one of: {}", choices.join(", ")),
        ),
        Fault::Shape => (
            format!("field `{name}` has a value of no shape the host reads"),
            "write a text, a number, true/false, a date, a list of them, `{ file = \"..\" }` or a list of part tables".to_owned(),
        ),
        Fault::LanguagesNotText => {
            let english = value.get("en").and_then(Toml::as_str).unwrap_or("..");
            (
                format!("field `{name}` ({basic}) takes no table of languages; only `line` and `prose` fields do"),
                format!("write one text: `{name} = {}`", Toml::String(english.to_owned())),
            )
        }
        Fault::PartsNotOwned => (
            format!("field `{name}` is not an owned field, so it takes no list of part tables"),
            "write a value or a list of values".to_owned(),
        ),
        Fault::OwnedNotParts => (
            format!("field `{name}` is an owned field: its records are parts"),
            format!("write it as a list of part tables (`{name} = [{{ .. }}]`)"),
        ),
        Fault::Secret => (
            format!("field `{name}` is secret: a sample never holds a secret"),
            "remove it".to_owned(),
        ),
    }
}

/// The kind a table name most likely means: the same key, a key with or without a trailing `s`, the nearest key, or the only kind.
pub(crate) fn meant<'a>(sheet: &'a Sheet, table: &str) -> Option<&'a SheetKind> {
    let keys = || sheet.kinds.iter().map(|k| k.key.as_str());
    let plural =
        |a: &str, b: &str| a.strip_suffix('s') == Some(b) || b.strip_suffix('s') == Some(a);
    let key = keys()
        .find(|k| plural(k, table))
        .or_else(|| nearest(table, keys()))
        .or_else(|| (sheet.kinds.len() == 1).then(|| keys().next()).flatten())?;
    sheet.kind(key)
}
