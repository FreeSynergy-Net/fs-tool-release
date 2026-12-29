//! Pattern: Specification (the field key `computed` of the module sheet: the host fills the field from the caller's actor, so no caller value and no word writes it).
//!
//! The sheet says it on the field row: `computed = "actor"`. The set of words is closed and grows only with a host release: today ONE word, `actor`. The JSON carries
//! it on the kind as `"computed": { "<field>": "actor" }`, beside `stamped`, and leaves the object out when no field is computed. A computed field is a single
//! `reference` or `text` field that is `read_only`, and it is never `stamped` as well (the host fills a field in one way only). A `reference` field targets the kind `Actor`.
//! The host fills the field from the caller the door has verified, never from the record that is written: a value in the written record is refused, not trusted.

use toml::{Table, Value};

/// The words of the key, closed: the host reads nothing else.
const WORDS: &[&str] = &["actor"];

/// The shape of a `computed` value: one of the words of the closed set.
pub(crate) fn shape(v: &Value) -> bool {
    v.as_str().is_some_and(|w| WORDS.contains(&w))
}

/// The computed fields of the own rows of `row`, `(field, word)`.
pub(crate) fn own(row: &Table) -> Vec<(String, String)> {
    let list = row.get("field").and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .filter_map(|f| {
            Some((
                f.get("name")?.as_str()?.to_owned(),
                f.get("computed")?.as_str()?.to_owned(),
            ))
        })
        .collect()
}

/// One field of the kind as the check needs it: `(name, basic word, multiple, read_only, target)`; the inherited fields are in the list.
pub(crate) type FieldFacts = (String, String, bool, bool, String);

/// The kind a computed `reference` field points at.
const ACTOR_KIND: &str = "Actor";

/// The checks of one kind: a computed field is a single `reference` or `text` field, `read_only`, and not `stamped` (`stamped` = the names of the stamped fields of the kind).
///
/// # Errors
/// A text naming the kind and the field.
pub(crate) fn check(
    kind: &str,
    computed: &[(String, String)],
    fields: &[FieldFacts],
    stamped: &[String],
) -> Result<(), String> {
    for (name, word) in computed {
        let facts = fields.iter().find(|(n, ..)| n == name);
        let Some((_, basic, multiple, read_only, target)) = facts else {
            return Err(format!(
                "kind `{kind}`: field `{name}` is `computed` but the kind has no such field"
            ));
        };
        if !["reference", "text"].contains(&basic.as_str()) || *multiple || !*read_only {
            return Err(format!(
                "kind `{kind}`: field `{name}` is `computed = \"{word}\"` but it must be a single reference or text field and `read_only` (found `{basic}`{}{})",
                if *multiple { ", multiple" } else { "" },
                if *read_only { "" } else { ", not read_only" }
            ));
        }
        if basic == "reference" && target != ACTOR_KIND {
            return Err(format!(
                "kind `{kind}`: field `{name}` is `computed = \"{word}\"` but its reference targets `{target}`, not `{ACTOR_KIND}`"
            ));
        }
        if stamped.contains(name) {
            return Err(format!(
                "kind `{kind}`: field `{name}` is both `computed` and `stamped`: the host fills a field in one way only"
            ));
        }
    }
    Ok(())
}
