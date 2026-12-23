//! Pattern: Specification (the kind keys `gives` and `exportable` of a repository kind, cut repository-kinds step `RP7b`, must `M2`: what a kind gives is a list of REFERENCES to item kinds of the object layer with their fields, never free words; the host resolves the names at start, the sheet checks the shape).

use crate::module_commands_fields::{known, rows, GIVE};
use toml::{Table, Value};

/// The kinds that carry no secret: a repository record is shown and exported, so no field of basic type `secret` may stand on it or on its platform (F1, F7).
pub(crate) const NO_SECRET_KINDS: &[&str] = &["Repository", "Platform"];

/// `exportable` is `true` or `false`; absent means no (fail closed, the host reads the absence as no).
/// `gives` is a list of `{ item, fields }` rows, each item named once.
///
/// # Errors
/// A text naming the kind and the problem.
pub(crate) fn check(kind: &Table, at: &str) -> Result<(), String> {
    let mut items: Vec<&str> = Vec::new();
    for give in rows(kind, "gives") {
        known(give, GIVE, &format!("{at}, a gives entry"))?;
        let item = give.get("item").and_then(Value::as_str).unwrap_or_default();
        if items.contains(&item) {
            return Err(format!("{at}: `gives` names the item `{item}` twice"));
        }
        items.push(item);
    }
    if kind.get("exportable").is_some_and(|v| !v.is_bool()) {
        return Err(format!("{at}: `exportable` must be true or false"));
    }
    Ok(())
}

/// A kind of [`NO_SECRET_KINDS`] has no own field of basic type `secret`.
///
/// # Errors
/// A text naming the kind and the field.
pub(crate) fn no_secret(kind: &Table, at: &str) -> Result<(), String> {
    let name = ["object", "kind"]
        .iter()
        .find_map(|k| kind.get(*k).and_then(Value::as_str));
    if !name.is_some_and(|n| NO_SECRET_KINDS.contains(&n)) {
        return Ok(());
    }
    for field in rows(kind, "field") {
        if field.get("basic").and_then(Value::as_str) == Some("secret") {
            let f = field.get("name").and_then(Value::as_str).unwrap_or("?");
            return Err(format!(
                "{at}: field `{f}` is a `secret`; a repository or platform record holds none (cut repository-kinds F1/F7)"
            ));
        }
    }
    Ok(())
}
