//! Pattern: Adapter (the `[sample]` section and the `[[source]]` rows of a program description become the wishes for ONE module: the
//! rows whose source names this module's contract, each tied to the kind of the sheet whose object type it names). Strict: an unknown
//! key is refused by name, never ignored.
//!
//! The keys of `[sample]` and of `[[sample.set]]` are the ones the strict reader of the generator of sample records knows. That reader is
//! no dependency yet, so the two key lists stand here ONCE; when the generator becomes a dependency its reader replaces them.

use toml::{Table, Value};

use crate::limits::{reason, DEFAULT_COUNT, DESCRIPTION_TEXT_MAX, RECORDS_PER_KIND_MAX};
use crate::{MakeError, Sheet};

/// The keys of `[sample]`.
pub const SAMPLE_KEYS: &[&str] = &["seed", "anchor", "forbid", "set"];

/// The keys of one `[[sample.set]]` row.
pub const SET_KEYS: &[&str] = &[
    "source", "form", "type", "count", "distinct", "empty", "cases", "invalid", "fixed", "fields",
    "full",
];

/// One wish for this module: the kind it fills, how many records it asks for, and the whole row (what the generator reads).
#[derive(Debug, Clone, PartialEq)]
pub struct Wish {
    /// The kind key of the sheet the wish fills.
    pub kind: String,
    /// The records it asks for (`count`, else [`DEFAULT_COUNT`]).
    pub count: u32,
    /// The `[[sample.set]]` row as written, with the `[sample]` keys `seed` and `anchor` beside it when the description has them.
    pub row: Table,
}

fn shape(detail: impl Into<String>) -> MakeError {
    MakeError::new(reason::DESCRIPTION_SHAPE, detail)
}

fn known(table: &Table, keys: &[&str], place: &str) -> Result<(), MakeError> {
    match table.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(key) => Err(MakeError::new(
            reason::WISH_UNKNOWN,
            format!("{place}.{key}"),
        )),
        None => Ok(()),
    }
}

/// The contract name of a `[[source]]` (`event` of `event@>=0.2.0, <0.3.0`).
fn contract_of(source: &Table) -> Option<&str> {
    source
        .get("contract")
        .and_then(Value::as_str)
        .map(|c| c.split('@').next().unwrap_or(c).trim())
}

/// The `[[source]]` with the number `n` (its key `n`, else its place counted from 1).
fn source_of(sources: &[Value], n: i64) -> Option<&Table> {
    let tables = sources.iter().filter_map(Value::as_table);
    let by_key = tables
        .clone()
        .find(|s| s.get("n").and_then(Value::as_integer) == Some(n));
    by_key.or_else(|| {
        usize::try_from(n)
            .ok()
            .and_then(|place| place.checked_sub(1))
            .and_then(|place| tables.clone().nth(place))
    })
}

/// The wishes for the module of `sheet` in the text of one description; a description without `[sample]` has none.
///
/// # Errors
/// `samples.description-too-large`, `samples.description-shape` (no TOML, a value of the wrong shape), `samples.wish-unknown-key`,
/// `samples.wish-kind` (a source that is not there or names no contract, a type no kind of the sheet has), `samples.too-many-records`.
pub fn read_wishes(text: &str, sheet: &Sheet) -> Result<Vec<Wish>, MakeError> {
    if text.len() > DESCRIPTION_TEXT_MAX {
        return Err(MakeError::new(
            reason::DESCRIPTION_TOO_LARGE,
            format!("{} bytes", text.len()),
        ));
    }
    let root: Table = text
        .parse()
        .map_err(|e: toml::de::Error| shape(e.message().to_owned()))?;
    let Some(sample) = root.get("sample") else {
        return Ok(Vec::new());
    };
    let sample = sample.as_table().ok_or_else(|| shape("sample"))?;
    known(sample, SAMPLE_KEYS, "sample")?;
    let sources = match root.get("source") {
        Some(Value::Array(all)) => all.as_slice(),
        Some(_) => return Err(shape("source")),
        None => &[],
    };
    let rows = match sample.get("set") {
        Some(Value::Array(all)) => all.as_slice(),
        Some(_) => return Err(shape("sample.set")),
        None => &[],
    };
    let mut wishes = Vec::new();
    for row in rows {
        let row = row.as_table().ok_or_else(|| shape("sample.set"))?;
        known(row, SET_KEYS, "sample.set")?;
        if let Some(wish) = wish_of(row, sample, sources, sheet)? {
            wishes.push(wish);
        }
    }
    Ok(wishes)
}

fn wish_of(
    row: &Table,
    sample: &Table,
    sources: &[Value],
    sheet: &Sheet,
) -> Result<Option<Wish>, MakeError> {
    let n = row
        .get("source")
        .and_then(Value::as_integer)
        .ok_or_else(|| shape("sample.set.source"))?;
    let source = source_of(sources, n)
        .ok_or_else(|| MakeError::new(reason::WISH_KIND, format!("source {n}")))?;
    let contract = contract_of(source)
        .ok_or_else(|| MakeError::new(reason::WISH_KIND, format!("source {n}: no contract")))?;
    if contract != sheet.contract {
        return Ok(None);
    }
    let object = row
        .get("type")
        .or_else(|| source.get("type"))
        .and_then(Value::as_str)
        .ok_or_else(|| MakeError::new(reason::WISH_KIND, format!("source {n}: no type")))?;
    let kind = sheet
        .kind_of_object(object)
        .ok_or_else(|| MakeError::new(reason::WISH_KIND, object))?;
    let count = match row.get("count") {
        None => DEFAULT_COUNT,
        Some(value) => value
            .as_integer()
            .and_then(|c| u32::try_from(c).ok())
            .ok_or_else(|| shape("sample.set.count"))?,
    };
    if usize::try_from(count).map_or(true, |c| c > RECORDS_PER_KIND_MAX) {
        return Err(MakeError::new(
            reason::TOO_MANY_RECORDS,
            format!("{}: {count}", kind.key),
        ));
    }
    let mut whole = row.clone();
    for key in ["seed", "anchor"] {
        if let Some(value) = sample.get(key) {
            whole.insert(key.into(), value.clone());
        }
    }
    Ok(Some(Wish {
        kind: kind.key.clone(),
        count,
        row: whole,
    }))
}
