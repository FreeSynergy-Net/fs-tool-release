//! Pattern: Adapter (forms) - the `[[message]]` rows of a form file (`elem`, `key`, `lang`, `text`: one row per language) become ONE `[[text]]`
//! row per key (`elem`, `key`, and `common` and/or `map`, plus `reason`), as CUT-text-objects 3.3 and 3.7 step 2 say.
//!
//! * a key whose texts equal a shared text in every language: `common = "<id>"` and nothing else (the program prefix of the key goes);
//! * a key that agrees with a shared text in some languages only: `common = "<id>"`, the other languages in `map`, and `reason = "TODO"`
//!   (the gate keeps it red until a person writes the reason);
//! * every other key: `map = { de = "...", en = "..." }`.
//!
//! The rest of the file is kept as it is (comments, order); the `[[text]]` rows stand where the first `[[message]]` row stood.

use std::collections::BTreeMap;

use toml_edit::{value, ArrayOfTables, DocumentMut, InlineTable, Item, Table};

use crate::error::PackError;
use crate::fold::{Common, Relation};

/// The result of folding one form file.
#[derive(Debug, PartialEq, Eq)]
pub struct FoldedForm {
    /// The new text of the file.
    pub toml: String,
    /// `[[text]]` rows written.
    pub rows: usize,
    /// Of them: `common` alone.
    pub exact: usize,
    /// Of them: `common` and `map` and `reason = "TODO"`.
    pub partial: usize,
}

fn bad(why: &str) -> PackError {
    PackError::Check(vec![why.to_owned()])
}

fn text(table: &Table, field: &str, at: usize) -> Result<String, PackError> {
    let found = table.get(field).and_then(Item::as_str);
    found
        .map(str::to_owned)
        .ok_or_else(|| bad(&format!("[[message]] row {at}: no text `{field}`")))
}

fn row(key: &str, texts: &BTreeMap<String, String>, common: &Common) -> (Table, Relation) {
    let relation = common.relation(texts);
    let mut table = Table::new();
    table["elem"] = value(format!("text:{key}"));
    table["key"] = value(key);
    let mut map = InlineTable::new();
    match &relation {
        Relation::Exact(id) => table["common"] = value(id.as_str()),
        Relation::Partial(id) => {
            table["common"] = value(id.as_str());
            for (tag, message) in texts
                .iter()
                .filter(|(t, m)| common.says(id, t) != Some(m.as_str()))
            {
                map.insert(tag, message.as_str().into());
            }
            table["map"] = value(map);
            table["reason"] = value("TODO");
        }
        Relation::None => {
            for (tag, message) in texts {
                map.insert(tag, message.as_str().into());
            }
            table["map"] = value(map);
        }
    }
    (table, relation)
}

/// Folds the `[[message]]` rows of the form file `source`.
///
/// # Errors
/// The file is no TOML, a row lacks `key`, `lang` or `text`, or a language of a key is given twice.
pub fn fold_form(source: &str, common: &Common) -> Result<FoldedForm, PackError> {
    let mut doc: DocumentMut = source.parse().map_err(|e| bad(&format!("not TOML: {e}")))?;
    let rows = doc
        .get("message")
        .and_then(Item::as_array_of_tables)
        .cloned();
    let Some(rows) = rows else {
        return Ok(FoldedForm {
            toml: source.to_owned(),
            rows: 0,
            exact: 0,
            partial: 0,
        });
    };
    let mut by_key: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for (i, table) in rows.iter().enumerate() {
        let (key, lang, message) = (
            text(table, "key", i + 1)?,
            text(table, "lang", i + 1)?,
            text(table, "text", i + 1)?,
        );
        if !by_key.contains_key(&key) {
            order.push(key.clone());
        }
        if by_key
            .entry(key.clone())
            .or_default()
            .insert(lang.clone(), message)
            .is_some()
        {
            return Err(bad(&format!("key `{key}`: language {lang} is given twice")));
        }
    }
    doc.remove("message");
    let mut folded = ArrayOfTables::new();
    let (mut exact, mut partial) = (0, 0);
    for key in &order {
        let (table, relation) = row(key, &by_key[key], common);
        match relation {
            Relation::Exact(_) => exact += 1,
            Relation::Partial(_) => partial += 1,
            Relation::None => {}
        }
        folded.push(table);
    }
    doc["text"] = Item::ArrayOfTables(folded);
    Ok(FoldedForm {
        toml: doc.to_string(),
        rows: order.len(),
        exact,
        partial,
    })
}
