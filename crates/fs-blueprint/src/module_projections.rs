//! Pattern: Specification (the top key `projections`: the named shapes a native word may read, `{ <name>: { words, kinds: [{ kind, fields }] } }`; the host checks the same rules at start, so a sheet that passes here also starts).

use serde_json::Value as Json;
use std::collections::BTreeSet;
use toml::{Table, Value};

fn word(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

/// A non-empty list of words.
fn word_list(v: Option<&Value>) -> Option<Vec<&str>> {
    let list = v?.as_array()?;
    let words: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
    (!words.is_empty() && words.len() == list.len() && list.iter().all(word)).then_some(words)
}

/// The shape of the whole key: a table of projections, each with `words` and `kinds` (rows of `kind` and `fields`), no other key.
///
/// # Errors
/// A text naming the projection and the problem.
pub(crate) fn shape(doc: &Table) -> Result<(), String> {
    let Some(all) = doc.get("projections") else {
        return Ok(());
    };
    let all = all.as_table().ok_or("`projections` is a table of names")?;
    for (name, spec) in all {
        let at = format!("projection `{name}`");
        let spec = spec.as_table().ok_or(format!("{at}: not a table"))?;
        if let Some(extra) = spec
            .keys()
            .find(|k| !["words", "kinds", "forms"].contains(&k.as_str()))
        {
            return Err(format!("{at}: unknown field `{extra}`"));
        }
        // the page forms that may read the projection: `<name>@<x.y.z>`, at least one, none twice
        if let Some(listed) = spec.get("forms") {
            let entries = listed.as_array().is_some_and(|l| !l.is_empty());
            if !entries || !crate::module_commands_forms::forms(listed) {
                return Err(format!(
                    "{at}: `forms` lists `<name>@<x.y.z>` entries, at least one, none twice"
                ));
            }
        }
        word_list(spec.get("words"))
            .ok_or(format!("{at}: `words` lists the native words that read it"))?;
        let kinds = spec
            .get("kinds")
            .and_then(Value::as_array)
            .filter(|k| !k.is_empty())
            .ok_or(format!("{at}: `kinds` lists at least one kind"))?;
        for entry in kinds {
            let entry = entry
                .as_table()
                .ok_or(format!("{at}: a kind entry is a table"))?;
            if let Some(extra) = entry
                .keys()
                .find(|k| !["kind", "fields"].contains(&k.as_str()))
            {
                return Err(format!("{at}: unknown field `{extra}` in a kind entry"));
            }
            entry
                .get("kind")
                .filter(|k| word(k))
                .ok_or(format!("{at}: an entry names a `kind`"))?;
            word_list(entry.get("fields")).ok_or(format!("{at}: an entry lists `fields`"))?;
        }
    }
    Ok(())
}

/// Every `words` entry of a projection names a command of the sheet (`[[commands]]` `capability`): a typo would bind the projection to no native at all.
///
/// # Errors
/// A text naming the projection and the word that no command declares.
pub(crate) fn words_declared(doc: &Table) -> Result<(), String> {
    let Some(all) = doc.get("projections").and_then(Value::as_table) else {
        return Ok(());
    };
    let declared: BTreeSet<&str> = crate::module_commands_fields::rows(doc, "commands")
        .filter_map(|c| c.get("capability").and_then(Value::as_str))
        .collect();
    for (name, spec) in all {
        for w in word_list(spec.get("words")).unwrap_or_default() {
            if !declared.contains(w) {
                return Err(format!(
                    "projection `{name}`: the word `{w}` is no command of this sheet (declare it under [[commands]])"
                ));
            }
        }
    }
    Ok(())
}

/// The name of a form entry `<name>@<version>`: what stands before the `@`.
fn form_name(entry: &str) -> &str {
    entry.split_once('@').map_or(entry, |(name, _)| name)
}

/// The projections against the RESOLVED kinds of the generated JSON: the kind is in the sheet, every named field exists in it, none is a `secret`, none stands twice, the naming field is listed, a kind stands once per projection.
///
/// # Errors
/// A text naming the projection, the kind and the problem.
pub(crate) fn against_kinds(json: &Json) -> Result<(), String> {
    let Some(all) = json.get("projections").and_then(Json::as_object) else {
        return Ok(());
    };
    let kinds = json.get("kinds").and_then(Json::as_array);
    let hosted: BTreeSet<&str> = kinds
        .into_iter()
        .flatten()
        .flat_map(|k| k["forms"].as_array().into_iter().flatten())
        .filter_map(Json::as_str)
        .map(form_name)
        .collect();
    for (name, spec) in all {
        for form in spec["forms"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
        {
            if hosted.contains(form_name(form)) {
                return Err(format!(
                    "projection `{name}`: the form `{form}` has the name of a form of a hosted kind (the name counts, whatever the version) (a projection grants page forms only)"
                ));
            }
        }
        let mut seen = BTreeSet::new();
        for entry in spec["kinds"].as_array().into_iter().flatten() {
            let key = entry["kind"].as_str().unwrap_or_default();
            let at = format!("projection `{name}`, kind `{key}`");
            if !seen.insert(key) {
                return Err(format!("{at}: listed twice"));
            }
            let kind = kinds
                .into_iter()
                .flatten()
                .find(|k| k["kind"] == key)
                .ok_or(format!("{at}: no such kind in this sheet"))?;
            let declared = kind["fields"].as_array().ok_or(format!(
                "{at}: the kind declares no fields, so nothing can be projected"
            ))?;
            let mut listed = BTreeSet::new();
            for field in entry["fields"].as_array().into_iter().flatten() {
                let field = field.as_str().unwrap_or_default();
                let found = declared
                    .iter()
                    .find(|d| d["name"] == field)
                    .ok_or(format!("{at}: no field `{field}`"))?;
                if found["basic"] == "secret" {
                    return Err(format!("{at}: `{field}` is a secret and never leaves"));
                }
                if !listed.insert(field) {
                    return Err(format!("{at}: `{field}` is listed twice"));
                }
            }
            if let Some(naming) = kind["names"].as_str().filter(|n| !listed.contains(n)) {
                return Err(format!("{at}: the naming field `{naming}` must be listed"));
            }
        }
    }
    Ok(())
}
