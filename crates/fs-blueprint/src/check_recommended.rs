//! Pattern: Visitor (one walk over the Composite of places of a forms description; deviation: a recursive function, there is only one question to ask).
//!
//! Rule 7 of the cut "several sources per view": a recommended module may feed only `also` sources, never the `source` of a place, so that its
//! absence never empties a place. The host reads a place's source like this (`fs-forms-layout` `source_of.rs`, `check_sources.rs`): source number
//! `n` is the n-th `[[source]]` of the file (its key `n` is not read), a block without `source` reads source 1, and a grouping binding may name a
//! source of its own (the heads of a board). Actions and menu entries call commands and feed nothing.
//! Limits, said honestly: a `fill` has its places in a template the blueprint does not have, so it is not judged here; an embedded frontend is
//! another file.

use crate::error::Coded;
use crate::kit::Kind;
use crate::model::{Blueprint, Module};
use crate::sink::Sink;
use std::collections::BTreeSet;

/// The host admits a module of kind `standard` only: a weak row of another kind would be a promise nobody keeps.
pub(crate) fn recommended_kind(s: &mut Sink, m: &Module, declared: Option<Kind>) {
    if m.recommended && declared.is_some_and(|d| d != Kind::Standard) {
        s.err(
            Coded::new("module-recommended-kind")
                .with("module", m.name.as_str())
                .with("kind", m.kind.as_str()),
        );
    }
}

/// One finding per frontend and source number that a place reads from a recommended module.
pub(crate) fn recommended_feeds(s: &mut Sink, bp: &Blueprint) {
    for f in &bp.frontend {
        // a file that is not there or no TOML is the finding of `check_front`
        let Some(doc) = s
            .view
            .read(&f.layout)
            .and_then(|t| t.parse::<toml::Table>().ok())
        else {
            continue;
        };
        let mut read = BTreeSet::new();
        for page in tables(&doc, "page") {
            places(page, &mut read);
        }
        let sources: Vec<&toml::Table> = tables(&doc, "source").collect();
        for n in read {
            let module = usize::try_from(n)
                .ok()
                .and_then(|n| sources.get(n.checked_sub(1)?))
                .and_then(|t| t.get("contract")?.as_str())
                .and_then(|c| c.split('@').next());
            if let Some(module) = module.filter(|m| bp.only_recommended(m)) {
                s.err(
                    Coded::new("module-recommended-feeds-place")
                        .with("path", f.layout.as_str())
                        .with("module", module)
                        .with("source", n.to_string()),
                );
            }
        }
    }
}

/// The tables of the list `key` of `t`.
fn tables<'t>(t: &'t toml::Table, key: &str) -> impl Iterator<Item = &'t toml::Table> {
    t.get(key)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(toml::Value::as_table)
}

/// The source numbers the places below `node` (a page or a frame) read.
fn places(node: &toml::Table, read: &mut BTreeSet<i64>) {
    for p in tables(node, "place") {
        if p.contains_key("block") {
            read.insert(source(p).unwrap_or(1));
            read.extend(tables(p, "bind").filter_map(source));
        }
        places(p, read);
    }
}

/// The key `source` of a block or a binding.
fn source(t: &toml::Table) -> Option<i64> {
    t.get("source").and_then(toml::Value::as_integer)
}
