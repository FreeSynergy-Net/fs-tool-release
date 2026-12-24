//! Pattern: Specification (the field key `stamped` and the kind key `append_only` of the module sheet, for the host's record-create port: a stamped field is filled by the host and refuses a caller value; an append-only kind is created once and never updated or deleted by the seat).
//!
//! The sheet says it on the field row: `stamped = "now"` (host clock), `stamped = "initiator"` (the door's stamp only) or `stamped = { sequence = { within = "<field>" } }` (the host assigns 1 + the highest of that parent at the started phase). The JSON carries ONE kind-level object `stamped`: `{ "<field>": "now" | "initiator" | { "sequence": { "within": "<field>" } } }`, the way `owned` is carried.

use toml::{Table, Value};

/// The shape of a `stamped` value: the word `now`, the word `initiator`, or a table with exactly `sequence = { within = "<name>" }`.
pub(crate) fn shape(v: &Value) -> bool {
    match v {
        Value::String(s) => s == "now" || s == "initiator",
        Value::Table(t) => {
            t.len() == 1
                && t.get("sequence")
                    .and_then(Value::as_table)
                    .is_some_and(|s| {
                        s.len() == 1
                            && s.get("within")
                                .and_then(Value::as_str)
                                .is_some_and(|w| !w.trim().is_empty())
                    })
        }
        _ => false,
    }
}

/// What the basic type of a stamped field must be, by the stamp: `now` a date or time word, `initiator` a reference or text, `sequence` an integer.
fn fits(stamp: &Value, basic: &str) -> bool {
    match stamp {
        Value::String(s) if s == "now" => ["dateTime", "date", "time"].contains(&basic),
        Value::String(_) => ["reference", "text"].contains(&basic),
        _ => basic == "integer",
    }
}

/// The stamps of the own rows of `row`, `(field, stamp, basic, multiple)`.
pub(crate) fn own(row: &Table) -> Vec<(String, Value, String, bool)> {
    let list = row.get("field").and_then(Value::as_array);
    list.into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .filter_map(|f| {
            let stamp = f.get("stamped")?;
            Some((
                f.get("name")?.as_str()?.to_owned(),
                stamp.clone(),
                f.get("basic")?.as_str()?.to_owned(),
                f.get("multiple").and_then(Value::as_bool).unwrap_or(false),
            ))
        })
        .collect()
}

/// The checks of one kind: a stamped field has a basic type that can be stamped and is single; a `sequence` names, in `within`, a single `reference` field of the same kind (`fields` = the resolved `(name, basic, multiple)` of the kind, inherited ones too).
///
/// # Errors
/// A text naming the kind and the field.
pub(crate) fn check(
    kind: &str,
    stamps: &[(String, Value, String, bool)],
    fields: &[(String, String, bool)],
) -> Result<(), String> {
    for (name, stamp, basic, multiple) in stamps {
        if !fits(stamp, basic) || *multiple {
            return Err(format!(
                "kind `{kind}`: field `{name}` is `stamped` but its basic type `{basic}`{} cannot be stamped that way (now: date, dateTime, time; initiator: reference, text; sequence: integer; never multiple)",
                if *multiple { " (multiple)" } else { "" }
            ));
        }
        if let Some(within) = stamp
            .get("sequence")
            .and_then(|s| s.get("within"))
            .and_then(Value::as_str)
        {
            let ok = fields
                .iter()
                .any(|(n, b, m)| n == within && b == "reference" && !m);
            if !ok {
                return Err(format!(
                    "kind `{kind}`: field `{name}`: `sequence` names `{within}`, which is no single reference field of the kind"
                ));
            }
        }
    }
    Ok(())
}

/// A kind with `append_only = true` has no command that updates or deletes its objects: such a command would promise what the host refuses (the commands of the kind are those whose `object` is the kind's `kind` key).
pub(crate) fn append_only_has_no_writer(
    doc: &Table,
    kind: &Table,
    name: &str,
    at: &str,
) -> Result<(), String> {
    if kind.get("append_only").and_then(Value::as_bool) != Some(true) {
        return Ok(());
    }
    for c in crate::module_commands_fields::rows(doc, "commands") {
        let on = c.get("object").and_then(Value::as_str) == Some(name);
        let activity = c.get("activity").and_then(Value::as_str);
        if on && matches!(activity, Some("Update" | "Delete")) {
            let capability = c.get("capability").and_then(Value::as_str).unwrap_or("?");
            return Err(format!(
                "{at}: `append_only` but command `{capability}` has the activity {} on it",
                activity.unwrap_or_default()
            ));
        }
    }
    Ok(())
}
