//! Pattern: Adapter - the text objects of `ActivityStreams` 2 (`*.as2.json`: a `Collection` of `fs:Text` with `id`, `summary` and
//! `contentMap`) become the one source form of this crate (`id = message` per language), so the check and the packer stay ONE.
//!
//! An item is `{"type": "fs:Text", "id": "common.ok", "summary": "what it means, for translators", "contentMap": {"en": "OK", "de": "OK"}}`.
//! The `summary` is the meaning and is required (the translator reads it); a message of another type is not a text and is a problem, not
//! skipped. An id that a `.mf2` file or another object already gives is a problem.

use std::path::Path;

use serde_json::Value;

use crate::error::PackError;
use crate::locale;
use crate::source::{entries, id_ok, Source};

/// The text of one message as the `id = message` form writes it: a message over several lines goes on indented.
fn entry(id: &str, message: &str) -> String {
    format!("{id} = {}\n", message.replace('\n', "\n  "))
}

/// Adds the `fs:Text` objects of the file `path` to `sources` (a language that has no source yet gets one); every problem found is pushed to
/// `problems`, none stops the others.
pub(crate) fn add_file(path: &Path, sources: &mut Vec<Source>, problems: &mut Vec<String>) {
    let at = path.display();
    let parsed = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|e| e.to_string()));
    let root = match parsed {
        Ok(value) => value,
        Err(why) => {
            problems.push(format!("{at}: {why}"));
            return;
        }
    };
    let Some(items) = root.get("items").and_then(Value::as_array) else {
        problems.push(format!("{at}: no `items` list (a Collection of fs:Text)"));
        return;
    };
    for (n, item) in items.iter().enumerate() {
        let id = item.get("id").and_then(Value::as_str).unwrap_or("");
        let here = format!("{at}: item {} (`{id}`)", n + 1);
        if item.get("type").and_then(Value::as_str) != Some("fs:Text") {
            problems.push(format!("{here}: its type is not `fs:Text`"));
        } else if !id_ok(id) {
            problems.push(format!("{here}: the id is no identifier"));
        } else if item
            .get("summary")
            .and_then(Value::as_str)
            .is_none_or(|s| s.trim().is_empty())
        {
            problems.push(format!(
                "{here}: no `summary` (the meaning, for translators)"
            ));
        } else if let Some(map) = item.get("contentMap").and_then(Value::as_object) {
            add_messages(&here, id, map, sources, problems);
        } else {
            problems.push(format!("{here}: no `contentMap`"));
        }
    }
}

fn add_messages(
    here: &str,
    id: &str,
    map: &serde_json::Map<String, Value>,
    sources: &mut Vec<Source>,
    problems: &mut Vec<String>,
) {
    for (tag, message) in map {
        let message = message.as_str().unwrap_or("");
        let language = match locale::canonical(tag) {
            Ok(language) => language,
            Err(why) => {
                problems.push(format!("{here}: {why}"));
                continue;
            }
        };
        if message.trim().is_empty() {
            problems.push(format!("{here}: {language} has no message"));
            continue;
        }
        let at = sources.iter().position(|s| s.language == language);
        let index = at.unwrap_or_else(|| {
            sources.push(Source {
                language: language.clone(),
                text: String::new(),
            });
            sources.len() - 1
        });
        let source = &mut sources[index];
        if entries(&source.text).0.iter().any(|e| e.id == id) {
            problems.push(format!("{here}: {} is given twice", source.language));
        } else {
            source.text.push_str(&entry(id, message));
        }
    }
}

/// All `*.as2.json` files of `dir` (sorted by name) added to `sources`.
pub(crate) fn add_dir(
    dir: &Path,
    sources: &mut Vec<Source>,
    problems: &mut Vec<String>,
) -> Result<(), PackError> {
    let io = |e: std::io::Error| PackError::Io(format!("{}: {e}", dir.display()));
    let mut files: Vec<_> = Vec::new();
    for item in std::fs::read_dir(dir).map_err(io)? {
        let path = item.map_err(io)?.path();
        let named = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if named.ends_with(".as2.json") && path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    for path in files {
        add_file(&path, sources, problems);
    }
    Ok(())
}
