//! Pattern: Adapter (the other direction of `as2.rs`) - the `.mf2` pairs of a module become ONE file of AS2 text objects, one `fs:Text`
//! per id with all its languages inside (CUT-text-objects 3.7 step 4). The check of the packer runs first, so a folded file is always sound.
//!
//! The meaning of a text (`summary`, what the translator reads) is not known to a tool: it is written as `TODO: say what this text means`,
//! which the packer takes and the gate `texts-check` (TX-7) keeps red for new files until a person writes it. A text that equals a shared
//! text of the common set in every language is reported (`same_as_common`), never dropped: a module text cannot hold a reference.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::check;
use crate::error::PackError;
use crate::source::{entries, Source};

/// The placeholder for a meaning nobody has written yet.
pub const TODO_MEANING: &str = "TODO: say what this text means";

/// The shared texts: id -> language -> message (read from a `common.as2.json`).
#[derive(Debug, Default, Clone)]
pub struct Common(BTreeMap<String, BTreeMap<String, String>>);

impl Common {
    /// Reads the objects of the file `path` (`fs:Text` items with `id` and `contentMap`).
    ///
    /// # Errors
    /// The file cannot be read or is not a Collection of text objects.
    pub fn read(path: &Path) -> Result<Self, PackError> {
        let bad = |why: String| PackError::Check(vec![format!("{}: {why}", path.display())]);
        let text = std::fs::read_to_string(path)
            .map_err(|e| PackError::Io(format!("{}: {e}", path.display())))?;
        let root: Value = serde_json::from_str(&text).map_err(|e| bad(e.to_string()))?;
        let items = root
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("no `items` list".to_owned()))?;
        let mut all = BTreeMap::new();
        for item in items {
            let id = item.get("id").and_then(Value::as_str).unwrap_or_default();
            let map = item.get("contentMap").and_then(Value::as_object);
            let Some(map) = map.filter(|_| !id.is_empty()) else {
                return Err(bad(format!("item `{id}` has no id or no `contentMap`")));
            };
            let messages = map
                .iter()
                .filter_map(|(tag, m)| m.as_str().map(|m| (tag.clone(), m.to_owned())))
                .collect();
            all.insert(id.to_owned(), messages);
        }
        Ok(Self(all))
    }

    /// How the texts of a form row (`messages`: language -> message) relate to the shared set: `Exact` when one shared text says the same in
    /// every language of the row and has no other; else `Partial` for the shared text that agrees in the most languages (at least one) and
    /// differs in another; else `None`. The first shared id (ascending) wins a tie, so the answer never depends on the order of the file.
    pub(crate) fn relation(&self, messages: &BTreeMap<String, String>) -> Relation {
        if let Some(id) = self.same_as(messages) {
            return Relation::Exact(id.to_owned());
        }
        let mut best: Option<(usize, &str)> = None;
        for (id, shared) in &self.0 {
            let agree = messages
                .iter()
                .filter(|(tag, m)| shared.get(*tag) == Some(*m))
                .count();
            if agree > 0 && best.is_none_or(|(most, _)| agree > most) {
                best = Some((agree, id));
            }
        }
        best.map_or(Relation::None, |(_, id)| Relation::Partial(id.to_owned()))
    }

    /// The id of the shared text that says exactly `messages` in every language it has and in no other, if there is one.
    fn same_as(&self, messages: &BTreeMap<String, String>) -> Option<&str> {
        self.0
            .iter()
            .find(|(_, shared)| *shared == messages)
            .map(|(id, _)| id.as_str())
    }
}

/// How a text relates to the common set.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Relation {
    /// The same in every language.
    Exact(String),
    /// The same in some languages, different in others: a person decides.
    Partial(String),
    /// Nothing in common.
    None,
}

/// The shared text `id` says in language `tag` (for the fold of a form).
impl Common {
    pub(crate) fn says(&self, id: &str, tag: &str) -> Option<&str> {
        self.0.get(id)?.get(tag).map(String::as_str)
    }
}

/// The result of a fold: the file and what is worth a look.
#[derive(Debug, PartialEq, Eq)]
pub struct Folded {
    /// The text of the `*.as2.json` file (one object per line, sorted by id).
    pub json: String,
    /// `(id, shared id)`: this text says what the shared text says, in every language.
    pub same_as_common: Vec<(String, String)>,
}

fn quoted(text: &str) -> String {
    serde_json::to_string(text).expect("a string is always JSON")
}

/// Folds the sources (one per language, `id = message`) into AS2 text objects.
///
/// # Errors
/// The sources are not sound (a missing pair, different variables, a message that does not parse): the same problems the packer names.
pub fn fold(sources: &[Source], common: &Common) -> Result<Folded, PackError> {
    check::languages(sources).map_err(PackError::Check)?;
    let mut by_id: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for source in sources {
        for entry in entries(&source.text).0 {
            by_id
                .entry(entry.id)
                .or_default()
                .insert(source.language.clone(), entry.message);
        }
    }
    let mut lines = Vec::new();
    let mut same = Vec::new();
    for (id, messages) in &by_id {
        if let Some(shared) = common.same_as(messages) {
            same.push((id.clone(), shared.to_owned()));
        }
        let map: Vec<String> = messages
            .iter()
            .map(|(tag, m)| format!("{}: {}", quoted(tag), quoted(m)))
            .collect();
        lines.push(format!(
            "    {{\"type\": \"fs:Text\", \"id\": {}, \"summary\": {}, \"contentMap\": {{{}}}}}",
            quoted(id),
            quoted(TODO_MEANING),
            map.join(", ")
        ));
    }
    let json = format!(
        "{{\n  \"@context\": [\"https://www.w3.org/ns/activitystreams\", {{ \"fs\": \"https://freesynergy.net/ns#\" }}],\n  \"type\": \"Collection\",\n  \"items\": [\n{}\n  ]\n}}\n",
        lines.join(",\n")
    );
    Ok(Folded {
        json,
        same_as_common: same,
    })
}
