//! Pattern: Specification (what `commands.toml` may say: one row per field, with the predicate for what it holds; anything not listed is refused).

use crate::form::is_semver;
use std::collections::BTreeSet;
use toml::{Table, Value};

/// One known field of a table: its name, whether it must be there, and what it may hold.
pub(crate) struct Field(&'static str, bool, fn(&Value) -> bool);

fn word(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn text(v: &Value) -> bool {
    v.is_str()
}
fn flag(v: &Value) -> bool {
    v.is_bool()
}
fn number(v: &Value) -> bool {
    v.is_integer() || v.as_float().is_some_and(f64::is_finite)
}
/// Anything JSON can say: no date-time, no `inf` or `nan` at any depth.
fn plain(v: &Value) -> bool {
    match v {
        Value::Datetime(_) => false,
        Value::Float(f) => f.is_finite(),
        Value::Array(a) => a.iter().all(plain),
        Value::Table(t) => t.values().all(plain),
        _ => true,
    }
}
fn tables(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(Value::is_table))
}
fn names(v: &Value) -> bool {
    let group = |g: &Value| g.as_array().is_some_and(|g| g.iter().all(word));
    v.as_array().is_some_and(|a| a.iter().all(group))
}
/// A flat list of words (`extends`).
fn words(v: &Value) -> bool {
    v.as_array().is_some_and(|a| a.iter().all(word))
}
fn host_line(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| crate::package_host::host_need(s).is_some())
}
fn version(v: &Value) -> bool {
    v.as_str().is_some_and(is_semver)
}
fn choices(v: &Value) -> bool {
    v.as_array().is_some_and(|a| {
        a.iter().all(|c| {
            c.as_table()
                .is_some_and(|t| known(t, CHOICE, "choice").is_ok())
        })
    })
}
fn source(v: &Value) -> bool {
    v.as_table()
        .is_some_and(|t| known(t, PARAM_SOURCE, "source").is_ok())
}

/// The `[vault]` table: only that it is a table; what it says is typed by [`crate::module_vault::VaultProblem`] (unknown key, non-list, non-word are named there).
fn vault(v: &Value) -> bool {
    v.is_table()
}

/// A set version as the contract counts it: a whole number from 1.
fn counted(v: &Value) -> bool {
    v.as_integer()
        .is_some_and(|n| u32::try_from(n).is_ok_and(|n| n > 0))
}
/// The AI access of a kind (`ai_access`): the closed words of the object host. Anything else is refused here, never read as a default.
pub(crate) const AI_ACCESS: &[&str] = &["no", "read", "write"];
fn ai_access(v: &Value) -> bool {
    v.as_str().is_some_and(|s| AI_ACCESS.contains(&s))
}
/// The word of the service shell: it opens only on the exact `optional`, so a third word is a mistake.
fn owner_need(v: &Value) -> bool {
    matches!(v.as_str(), Some("optional" | "required"))
}

/// The words a field may say when it takes one of a short list (`expect`: the closed words of `fs-interfaces` `Expect`). A word outside the list is refused here and names the list, because the host would read it as "required" (fail closed) and a typo must not turn into that silently.
const WORDS: &[(&str, &[&str])] = &[("expect", &["none", "required"])];

fn words_of(key: &str) -> Option<&'static [&'static str]> {
    WORDS.iter().find(|w| w.0 == key).map(|w| w.1)
}
fn expect_word(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| words_of("expect").is_some_and(|w| w.contains(&s)))
}

pub(crate) const TOP: &[Field] = &[
    Field("module", true, word),
    Field("contract", true, word),
    Field("contract_version", true, version),
    Field("commands", true, tables),
    Field("scope", false, word),
    Field("form_source_level", false, plain),
    // a sheet-only module (served by the shared object host): the oldest host that serves it, `>= 0.2`; the package `Requires` is generated from it
    Field("host", false, host_line),
    Field("requires", false, plain),
    Field("provides", false, plain),
    Field("owner", false, owner_need),
    Field("kinds", false, tables),
    Field("parents", false, tables),
    Field("vault", false, vault),
    // object layer 1b S2: the NAME of the rights rule of the whole package (`owner-only`); a sheet only names a rule
    Field("rights", false, word),
    // object layer: the named shapes a native word may read (`{ name: { words, kinds: [{ kind, fields }] } }`); checked against the resolved kinds at emit
    Field("projections", false, plain),
];
/// One `[[parents]]` row: the module that owns a parent kind, the exact version of its published catalog and the digest of that file (build time only, never written to `commands.json`).
pub(crate) const PARENT: &[Field] = &[
    Field("module", true, word),
    Field("version", true, version),
    Field("digest", true, word),
];
const KIND: &[Field] = &[
    Field("kind", true, word),
    Field("object", false, word),
    Field("names", false, word),
    Field("sets", false, tables),
    Field("absent", false, tables),
    Field("extends", false, words),
    Field("field", false, tables),
    Field("standard", false, word),
    Field("label", false, word),
    Field("rules", false, tables),
    // object layer 1e (person): the OLD command keys of a joined word, `[{ word, key }]`; the primary key stays `<kind>.<word>`
    Field("old_keys", false, tables),
    // object layer 1f (person G3): per-word facts of the generated words, TIGHTEN-ONLY `[{ word, human_only, expect, ask }]`
    Field("words", false, tables),
    // what an AI actor may do with the objects of this kind: `no` (default: it sees none and writes none), `read` or `write`; applied by the object host
    Field("ai_access", false, ai_access),
    // the forms of this kind the module delivers, `["<name>@<version>", ...]` (default none; the host serves them to the components)
    Field("forms", false, crate::module_commands_forms::forms),
    // who sees which record of the kind (the host reads it; the field names inside are checked by the host at start): one source object or a list; none = owner only
    Field("sees", false, crate::module_commands_sees::sees),
    // a record of this kind is created once and never updated or deleted by the seat (the host reads it)
    Field("append_only", false, flag),
];
/// One old command key of a kind: the function `word` it was served for and the old `key` (deprecated by being listed).
const OLD_KEY: &[Field] = &[Field("word", true, word), Field("key", true, word)];
/// The facts of one generated word of a kind (tighten-only: `human_only` can only be set, `expect` can only say `required`; `ask` = the NAME of the text object of the confirm question). A row that would weaken a word is refused at build time.
pub(crate) const WORD_FACT: &[Field] = &[
    Field("word", true, word),
    Field("human_only", false, flag),
    Field("expect", false, word),
    Field("ask", false, word),
];
/// One record rule of a kind (object layer 1b S2): the function `word` it guards, `says` = the NAME of the text object that gives the reason, `spec` = the condition as flat `path = text` pairs.
const RULE: &[Field] = &[
    Field("word", true, word),
    Field("says", true, word),
    Field("spec", true, plain),
];
/// One own field of a kind sheet (cut module-sheet D1): the same words as `FieldDescription` of fs-types.
pub(crate) const KIND_FIELD: &[Field] = &[
    Field("name", true, word),
    Field("basic", true, word),
    Field("required", false, flag),
    Field("multiple", false, flag),
    Field("label", true, word),
    Field("target", false, word),
    Field("choices", false, words),
    Field("read_only", false, flag),
    // the records of a reference field with `owned = true` go with their owner (trash, restore, purge); written as the kind's `owned` list
    Field("owned", false, flag),
    // the host fills this field and refuses a caller value: `"now"`, `"initiator"` or `{ sequence = { within = "<field>" } }` (written as the kind's `stamped` object)
    Field("stamped", false, crate::module_commands_stamped::shape),
    // for a `measure`: the dimension its unit belongs to (a lower kebab name, checked by fs-types)
    Field("dimension", false, word),
];
const SET: &[Field] = &[Field("set", true, word), Field("version", true, counted)];
const ABSENT: &[Field] = &[Field("function", true, word), Field("reason", true, word)];
pub(crate) const COMMAND: &[Field] = &[
    Field("capability", true, word),
    Field("object", true, word),
    Field("activity", true, word),
    Field("human_only", false, flag),
    Field("seat_only", false, flag),
    Field("reads", false, word),
    Field("access", false, word),
    Field("call", false, text),
    Field("label", false, word),
    Field("question", false, word),
    Field("revert", false, word),
    Field("one_of", false, names),
    Field("help", false, plain),
    Field("params", false, tables),
    Field("import", false, flag),
    Field("expect", false, expect_word),
];
/// Flags of a command that exclude each other (contract 0.7.0, `Declaration::of`): `human_only` with `seat_only`, and `seat_only` with `reads`. A flag counts as set when it is `true`; `reads` when it is there.
pub(crate) const COMMAND_EXCLUDES: &[(&str, &str)] =
    &[("human_only", "seat_only"), ("seat_only", "reads")];

/// A command that sets two flags which exclude each other is refused here, early and by name (the contract refuses it too, later).
pub(crate) fn excludes(t: &Table, pairs: &[(&str, &str)], at: &str) -> Result<(), String> {
    let set = |k: &str| t.get(k).is_some_and(|v| v.as_bool().unwrap_or(true));
    match pairs.iter().find(|(a, b)| set(a) && set(b)) {
        Some((a, b)) => Err(format!("{at}: `{a}` and `{b}` exclude each other")),
        None => Ok(()),
    }
}
pub(crate) const PARAM: &[Field] = &[
    Field("path", true, word),
    Field("type", false, word),
    Field("required", false, flag),
    Field("min", false, number),
    Field("max", false, number),
    Field("order", false, number),
    Field("choices", false, choices),
    Field("group", false, word),
    Field("label", false, word),
    Field("hint", false, word),
    Field("default", false, plain),
    Field("repeats", false, flag),
    Field("context", false, word),
    Field("source", false, source),
    Field("sees", false, word),
    Field("field", false, word),
    Field("carried", false, flag),
];
const CHOICE: &[Field] = &[Field("value", true, text), Field("label", true, word)];
const PARAM_SOURCE: &[Field] = &[Field("form", true, word), Field("scope", false, text)];

/// Every key of `t` is a known field that holds what it may, and every required field is there.
pub(crate) fn known(t: &Table, fields: &[Field], at: &str) -> Result<(), String> {
    for (key, value) in t {
        let Some(Field(_, _, fits)) = fields.iter().find(|f| f.0 == key) else {
            return Err(format!("{at}: unknown field `{key}`"));
        };
        if !fits(value) {
            let allowed =
                words_of(key).map_or(String::new(), |w| format!(" (allowed: {})", w.join(", ")));
            return Err(format!("{at}: `{key}` has the wrong form{allowed}"));
        }
    }
    match fields.iter().find(|f| f.1 && !t.contains_key(f.0)) {
        Some(f) => Err(format!("{at}: `{}` is missing", f.0)),
        None => Ok(()),
    }
}

pub(crate) fn rows<'a>(t: &'a Table, key: &str) -> impl Iterator<Item = &'a Table> {
    let list = t.get(key).and_then(Value::as_array);
    list.into_iter().flatten().filter_map(Value::as_table)
}

/// Every `[[kinds]]` entry and its rows are known; no kind stands twice.
pub(crate) fn kinds_known(doc: &Table) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    let mut old_keys = BTreeSet::new();
    for k in rows(doc, "kinds") {
        let name = k.get("kind").and_then(Value::as_str).unwrap_or("(no kind)");
        let here = format!("kind `{name}`");
        known(k, KIND, &here)?;
        for s in rows(k, "sets") {
            known(s, SET, &format!("{here}, a set"))?;
        }
        for a in rows(k, "absent") {
            known(a, ABSENT, &format!("{here}, an absent function"))?;
        }
        for r in rows(k, "rules") {
            known(r, RULE, &format!("{here}, a rule"))?;
        }
        for o in rows(k, "old_keys") {
            known(o, OLD_KEY, &format!("{here}, an old key"))?;
            let key = o.get("key").and_then(Value::as_str).unwrap_or_default();
            if !old_keys.insert(key) {
                return Err(format!(
                    "{here}: the old key `{key}` is listed twice in the package"
                ));
            }
        }
        crate::module_word_facts::check(k, &here)?;
        append_only_has_no_writer(doc, k, name, &here)?;
        for f in rows(k, "field") {
            known(f, KIND_FIELD, &format!("{here}, a field"))?;
        }
        if !seen.insert(name) {
            return Err(format!("{here} is declared twice"));
        }
    }
    Ok(())
}

/// A kind with `append_only = true` has no command that updates or deletes its objects: such a command would promise what the host refuses (the commands of the kind are those whose `object` is the kind's `kind` key).
fn append_only_has_no_writer(
    doc: &Table,
    kind: &Table,
    name: &str,
    at: &str,
) -> Result<(), String> {
    if kind.get("append_only").and_then(Value::as_bool) != Some(true) {
        return Ok(());
    }
    for c in rows(doc, "commands") {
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
