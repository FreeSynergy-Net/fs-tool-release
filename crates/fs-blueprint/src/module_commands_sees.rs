//! Pattern: Specification (the kind key `sees`: who sees a record of the kind; the shape only, the field names inside are checked by the host at start).

use toml::Value;

fn text_word(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

/// The source words of `sees` (who sees a record of the kind): exactly ONE of them per source object; none at all = owner only (the host's rule, so a sheet may leave the key out).
const SEES_SOURCES: &[&str] = &[
    "owner",
    "via",
    "through",
    "group",
    "by",
    "shipped",
    "published",
];
/// The other keys a `by` (stay) source may carry: names of fields, checked by the host at start.
const SEES_BY_KEYS: &[&str] = &["of", "on", "who", "at", "from", "until", "unless"];

/// One source object: exactly one source word; only a `by` source carries the stay keys, all of them text (a `shipped`, `owner` or `published` one is exactly `true`: the host reads `owner = true`, never text; a `by = "self"` one has `who`).
fn sees_source(v: &Value) -> bool {
    let Some(t) = v.as_table() else {
        return false;
    };
    let words: Vec<&String> = t
        .keys()
        .filter(|k| SEES_SOURCES.contains(&k.as_str()))
        .collect();
    if words.len() != 1 {
        return false;
    }
    let by = words[0] == "by";
    t.iter().all(|(k, val)| {
        if SEES_SOURCES.contains(&k.as_str()) {
            if k == "shipped" || k == "owner" || k == "published" {
                val.as_bool() == Some(true)
            } else {
                text_word(val)
            }
        } else {
            by && SEES_BY_KEYS.contains(&k.as_str())
        }
    })
}
/// `sees`: ONE source object or a LIST of them (OR-combined).
pub(crate) fn sees(v: &Value) -> bool {
    match v.as_array() {
        Some(list) => !list.is_empty() && list.iter().all(sees_source),
        None => sees_source(v),
    }
}
