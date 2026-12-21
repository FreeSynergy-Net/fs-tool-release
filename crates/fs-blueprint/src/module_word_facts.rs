//! Pattern: Specification (the checks of the `words` rows of a kind: the facts only tighten, name a word the kind really has, and each word once).
//!
//! The words a kind has are the functions of the sets it joined less what it declares absent; a typo in a fact would leave the word unprotected while the sheet looks protected, so it is refused at build time.

use std::collections::BTreeSet;

use toml::{Table, Value};

use crate::module_commands_fields::{known, rows, WORD_FACT};

/// The words the kind has: the functions of the sets it joined, less what it declares absent.
fn words_of_kind(kind: &Table) -> BTreeSet<String> {
    let shipped = fs_kernel_interfaces::function_sets::FunctionSets::shipped();
    let mut words = BTreeSet::new();
    for set in rows(kind, "sets") {
        let name = set.get("set").and_then(Value::as_str).unwrap_or_default();
        let version = set
            .get("version")
            .and_then(Value::as_integer)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or_default();
        for function in shipped.functions_of(name, version) {
            words.insert(function.word.clone());
        }
    }
    for absent in rows(kind, "absent") {
        if let Some(f) = absent.get("function").and_then(Value::as_str) {
            words.remove(f);
        }
    }
    words
}

/// A fact row only tightens: `human_only = false` and an `expect` other than `required` would weaken the word (the host refuses to start on one, so the build says it first).
fn tighten_only(row: &Table, at: &str) -> Result<(), String> {
    if row.get("human_only").and_then(Value::as_bool) == Some(false) {
        return Err(format!(
            "{at}: `human_only = false` would weaken the word (a fact can only be set)"
        ));
    }
    match row.get("expect").and_then(Value::as_str) {
        None | Some("required") => Ok(()),
        Some(other) => Err(format!(
            "{at}: `expect = \"{other}\"` would weaken the word (only `required` raises it)"
        )),
    }
}

/// Checks every `words` row of the kind row `k` (`here` names the kind in the messages).
///
/// # Errors
/// A text naming the first row that is unknown, weakens a word, names a word the kind lacks or repeats one.
pub(crate) fn check(k: &Table, here: &str) -> Result<(), String> {
    let has = words_of_kind(k);
    let mut worded = BTreeSet::new();
    for w in rows(k, "words") {
        let at = format!("{here}, the facts of a word");
        known(w, WORD_FACT, &at)?;
        tighten_only(w, &at)?;
        let word = w.get("word").and_then(Value::as_str).unwrap_or_default();
        if !has.contains(word) {
            return Err(format!(
                "{here}: the facts name the word `{word}`, which the kind does not have (a typo would leave the word unprotected)"
            ));
        }
        if !worded.insert(word) {
            return Err(format!("{here}: the facts of `{word}` are listed twice"));
        }
    }
    Ok(())
}
