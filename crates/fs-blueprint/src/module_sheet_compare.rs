//! Pattern: Visitor-free diff (two generated sheets in, a list of breaking changes out; the version rule is one small function): `fs-blueprint commands FOLDER --compare PREVIOUS`.
//!
//! A sheet's kinds, fields, words and commands are the public contract programs and forms bind to. Breaking: a removed or renamed kind, field, word or command; a field that turned
//! required; a changed basic type or `multiple`; a changed `object`; a changed word `expect`. Breaking in a PATCH (same `0.y`, or same major from 1.0) is red; the contract version must move.

use serde_json::Value;

fn rows<'a>(doc: &'a Value, key: &str) -> Vec<&'a Value> {
    doc.get(key)
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| a.iter().collect())
}

fn named<'a>(list: &[&'a Value], key: &str, name: &str) -> Option<&'a Value> {
    list.iter()
        .copied()
        .find(|r| r.get(key).and_then(Value::as_str) == Some(name))
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn fields(old: &Value, new: &Value, at: &str, out: &mut Vec<String>) {
    let (o, n) = (rows(old, "fields"), rows(new, "fields"));
    for f in &o {
        let name = text(f, "name");
        let Some(g) = named(&n, "name", name) else {
            out.push(format!("{at}: field `{name}` removed or renamed"));
            continue;
        };
        if text(f, "basic") != text(g, "basic") {
            out.push(format!(
                "{at}: field `{name}` changed its basic type {} -> {}",
                text(f, "basic"),
                text(g, "basic")
            ));
        }
        if flag(g, "required") && !flag(f, "required") {
            out.push(format!("{at}: field `{name}` turned required"));
        }
        if flag(f, "multiple") != flag(g, "multiple") {
            out.push(format!("{at}: field `{name}` changed `multiple`"));
        }
    }
}

fn words(old: &Value, new: &Value, at: &str, out: &mut Vec<String>) {
    let n = rows(new, "words");
    for w in rows(old, "words") {
        let name = text(w, "word");
        match named(&n, "word", name) {
            None => out.push(format!("{at}: word `{name}` removed or renamed")),
            Some(x) if text(w, "expect") != text(x, "expect") => {
                out.push(format!(
                    "{at}: word `{name}` changed its expect {} -> {}",
                    text(w, "expect"),
                    text(x, "expect")
                ));
            }
            Some(_) => {}
        }
    }
}

/// The breaking changes from `old` to `new` (both generated `commands.json` documents), one text each; empty = compatible.
#[must_use]
pub fn breaking(old: &Value, new: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let n = rows(new, "kinds");
    for k in rows(old, "kinds") {
        let name = text(k, "kind");
        let at = format!("kind `{name}`");
        let Some(m) = named(&n, "kind", name) else {
            out.push(format!("{at} removed or renamed"));
            continue;
        };
        if text(k, "object") != text(m, "object") {
            out.push(format!(
                "{at}: object changed {} -> {}",
                text(k, "object"),
                text(m, "object")
            ));
        }
        fields(k, m, &at, &mut out);
        words(k, m, &at, &mut out);
    }
    let c = rows(new, "commands");
    for k in rows(old, "commands") {
        let name = text(k, "capability");
        if named(&c, "capability", name).is_none() {
            out.push(format!("command `{name}` removed or renamed"));
        }
    }
    if !out.is_empty() && text(old, "contract_version") == text(new, "contract_version") {
        out.push(format!(
            "contract_version stays {} but the contract broke: it moves with a breaking change",
            text(new, "contract_version")
        ));
    }
    out
}

fn parts(v: &str) -> Option<(u64, u64)> {
    let mut p = v.split(['.', '-', '+']).map(str::parse::<u64>);
    Some((p.next()?.ok()?, p.next()?.ok()?))
}

/// Whether going from `old` to `new` may carry a breaking change: in 0.y the minor must go up, from 1.0 the major.
#[must_use]
pub fn may_break(old: &str, new: &str) -> bool {
    match (parts(old), parts(new)) {
        (Some((0, a)), Some((0, b))) => b > a,
        (Some((0, _)), Some((n, _))) => n > 0,
        (Some((a, _)), Some((b, _))) => b > a,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc() -> Value {
        json!({"contract_version": "0.1.0", "kinds": [{"kind": "movies", "object": "Movie",
            "fields": [{"name": "name", "basic": "text"}, {"name": "year", "basic": "number"}],
            "words": [{"word": "delete", "expect": "required"}]}], "commands": [{"capability": "movie.x"}]})
    }

    #[test]
    fn the_same_sheet_is_compatible_and_an_added_field_too() {
        assert_eq!(breaking(&doc(), &doc()), Vec::<String>::new());
        let mut n = doc();
        n["kinds"][0]["fields"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "extra", "basic": "text"}));
        assert_eq!(breaking(&doc(), &n), Vec::<String>::new());
    }

    #[test]
    fn removed_changed_and_required_are_breaking_and_the_contract_must_move() {
        let mut n = doc();
        n["kinds"][0]["fields"] =
            json!([{"name": "name", "basic": "multilineText", "required": true}]);
        n["kinds"][0]["words"] = json!([]);
        n["commands"] = json!([]);
        let b = breaking(&doc(), &n);
        for want in [
            "field `year` removed",
            "changed its basic type",
            "turned required",
            "word `delete` removed",
            "command `movie.x` removed",
            "contract_version stays",
        ] {
            assert!(b.iter().any(|m| m.contains(want)), "{want} in {b:?}");
        }
        n["contract_version"] = "0.2.0".into();
        assert!(!breaking(&doc(), &n)
            .iter()
            .any(|m| m.contains("contract_version")));
    }

    #[test]
    fn a_breaking_change_needs_the_minor_in_0_y_and_the_major_from_1_0() {
        assert!(!may_break("0.0.4", "0.0.5"));
        assert!(may_break("0.0.4", "0.1.0"));
        assert!(!may_break("1.2.0", "1.3.0"));
        assert!(may_break("1.2.0", "2.0.0"));
    }
}
