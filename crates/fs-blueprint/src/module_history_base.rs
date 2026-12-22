//! Pattern: Decorator over `PublishedKinds` (the base kind `history-entry`: append-only records with ONE writer, stamped by the host; the same names and rules as the object host's `history_kinds`).
//!
//! A kind that extends `history-entry` keeps no shared word (`sets = []`), and its `at` (the time) and `by` (the writer) stand read-only: the host stamps them, nobody writes them.

use fs_types::describe::PublishedKinds;
use fs_types::{BasicType, CheckedName as _, FieldDescription, KindName, TypeDescription};
use serde_json::Value as Json;
use toml::{Table, Value};

/// The words that name the base (the host reads both).
pub(crate) const BASES: [&str; 2] = ["history-entry", "HistoryEntry"];
/// The fields the host stamps: they must exist on a history kind and be read-only.
pub(crate) const STAMPED: [&str; 2] = ["at", "by"];

/// `inner` plus the base kind `history-entry`.
pub(crate) struct WithHistoryBase<'a> {
    inner: &'a dyn PublishedKinds,
    base: TypeDescription,
}

impl<'a> WithHistoryBase<'a> {
    pub(crate) fn new(inner: &'a dyn PublishedKinds) -> Self {
        let base = TypeDescription::new("history-entry", "history", "history", "history-entry")
            .field(
                FieldDescription::new("at", BasicType::DateTime)
                    .read_only()
                    .label("history-entry.at"),
            )
            .field(
                FieldDescription::new("by", BasicType::Reference)
                    .target("Person")
                    .read_only()
                    .label("history-entry.by"),
            );
        Self { inner, base }
    }
}

impl PublishedKinds for WithHistoryBase<'_> {
    fn kind(&self, name: &KindName) -> Option<&TypeDescription> {
        if BASES.contains(&name.as_str()) {
            Some(&self.base)
        } else {
            self.inner.kind(name)
        }
    }
}

fn extends_base(row: &Table) -> bool {
    row.get("extends")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|p| BASES.contains(&p))
}

/// A kind row that extends `history-entry` keeps no shared word, and the resolved JSON holds `at` and `by` read-only.
///
/// # Errors
/// A text naming the kind and the problem (the host refuses the same with `host.sheet.history`).
pub(crate) fn check(doc: &Table, json: &Json) -> Result<(), String> {
    for row in crate::module_commands_fields::rows(doc, "kinds") {
        if !extends_base(row) {
            continue;
        }
        let key = row.get("kind").and_then(Value::as_str).unwrap_or_default();
        let at = format!("kind `{key}` (a history entry)");
        if row
            .get("sets")
            .and_then(Value::as_array)
            .is_some_and(|s| !s.is_empty())
        {
            return Err(format!(
                "{at}: `sets` must be empty (no shared word is kept)"
            ));
        }
        let fields = json["kinds"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|k| k["kind"] == key)
            .and_then(|k| k["fields"].as_array());
        for stamped in STAMPED {
            let field = fields.into_iter().flatten().find(|f| f["name"] == stamped);
            match field {
                None => return Err(format!("{at}: the field `{stamped}` is missing")),
                Some(f) if f["read_only"] != true => {
                    return Err(format!("{at}: the field `{stamped}` must be read_only"));
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}
