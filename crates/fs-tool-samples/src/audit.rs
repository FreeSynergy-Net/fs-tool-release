//! Pattern: Specification (the word `samples.check`: an EXISTING `samples.toml` judged by the rules of the object host's sample start, every
//! fault at once, each with its place and its fix; nothing stops at the first fault).
//!
//! The rules: the file is at most 1 MiB and TOML; `source` is `"<module>.sample"`; `people` is a name or a list of names; every other
//! table is named by a KIND KEY of the sheet and is a list of records; every record has a non-empty `id`, unique in its kind; its fields
//! are fields of the kind and fit them (the shared rules of [`crate::rules`]); every required field the host does not write is given; a
//! reference to a `Person` names a sample person; a named file lies in `samples/` (at most 8 MiB) and is refused while the host cannot
//! store bytes yet.

use std::fmt;
use std::path::Path;

use toml::{Table, Value as Toml};

use crate::audit_record::record_faults;
use crate::audit_value::meant;
use crate::limits::OUTPUT_MAX;
use crate::{record_id, Sheet};

/// One fault of a sample file: where, what, and the fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The table (kind key as written), if the fault is inside one.
    pub table: Option<String>,
    /// The record: its place in the table (from 1) and its id if it has one.
    pub record: Option<(usize, Option<String>)>,
    /// What is wrong.
    pub problem: String,
    /// How to fix it.
    pub fix: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(table) = &self.table {
            write!(f, "table `{table}`, ")?;
        }
        match &self.record {
            Some((place, Some(id))) => write!(f, "record {place} (id `{id}`), ")?,
            Some((place, None)) => write!(f, "record {place} (no id), ")?,
            None => {}
        }
        write!(f, "{}; fix: {}", self.problem, self.fix)
    }
}

fn top(problem: String, fix: String) -> Finding {
    Finding {
        table: None,
        record: None,
        problem,
        fix,
    }
}

/// Every fault of the sample file `text` against `sheet`; `samples` is the folder of the files it names. Empty: the host takes it.
#[must_use]
pub fn audit(text: &str, sheet: &Sheet, samples: &Path) -> Vec<Finding> {
    if text.len() > OUTPUT_MAX {
        return vec![top(
            format!("the file has {} bytes, more than {OUTPUT_MAX}", text.len()),
            "split the samples or shorten them (at most 1 MiB)".into(),
        )];
    }
    let root: Table = match text.parse() {
        Ok(root) => root,
        Err(e) => {
            return vec![top(
                format!("the file is no TOML: {}", e.message()),
                "correct the TOML syntax".into(),
            )]
        }
    };
    let source = format!("{}.sample", sheet.module);
    let people: Vec<String> = match root.get("people") {
        Some(Toml::Array(all)) => all
            .iter()
            .filter_map(Toml::as_str)
            .map(str::to_owned)
            .collect(),
        Some(Toml::String(one)) => vec![one.clone()],
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for (key, value) in &root {
        match key.as_str() {
            "source" if value.as_str() == Some(&source) => {}
            "source" => out.push(top(
                format!("`source` is {value}, the module is `{}`", sheet.module),
                format!("write `source = \"{source}\"`"),
            )),
            "people"
                if matches!(value, Toml::String(_))
                    || value.as_array().is_some_and(|a| a.iter().all(Toml::is_str)) => {}
            "people" => out.push(top(
                "`people` is no name and no list of names".into(),
                "write `people = [\"ann\"]`".into(),
            )),
            _ => table(sheet, key, value, &people, samples, &mut out),
        }
    }
    out
}

fn table(
    sheet: &Sheet,
    key: &str,
    value: &Toml,
    people: &[String],
    samples: &Path,
    out: &mut Vec<Finding>,
) {
    let at = |problem: String, fix: String| Finding {
        table: Some(key.to_owned()),
        record: None,
        problem,
        fix,
    };
    let kind = if let Some(kind) = sheet.kind(key) {
        Some(kind)
    } else {
        let guess = meant(sheet, key);
        let fix = guess.map_or_else(
            || {
                format!(
                    "name the table by a kind key: {}",
                    sheet
                        .kinds
                        .iter()
                        .map(|k| format!("`{}`", k.key))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
            |k| format!("the kind key is `{}`: write `[[{}]]`", k.key, k.key),
        );
        out.push(at(
            format!("table `{key}` is not a kind key of the sheet"),
            fix,
        ));
        guess
    };
    let Some(entries) = value
        .as_array()
        .filter(|all| all.iter().all(Toml::is_table))
    else {
        out.push(at(
            format!("`{key}` is no list of records"),
            format!("write each record as `[[{key}]]`"),
        ));
        return;
    };
    let mut seen: Vec<String> = Vec::new();
    for (index, entry) in entries.iter().filter_map(Toml::as_table).enumerate() {
        let id = entry
            .get("id")
            .and_then(Toml::as_str)
            .filter(|id| !id.is_empty())
            .map(str::to_owned);
        let place = index + 1;
        let mut push = |problem: String, fix: String| {
            out.push(Finding {
                table: Some(key.to_owned()),
                record: Some((place, id.clone())),
                problem,
                fix,
            });
        };
        let kind_key = kind.map_or(key, |k| k.key.as_str());
        match &id {
            None => {
                let name = entry.get("name").and_then(Toml::as_str).unwrap_or("sample");
                push(
                    "the record has no `id`".into(),
                    format!("add `id = \"{}\"`", record_id(kind_key, name)),
                );
            }
            Some(id) if seen.contains(id) => push(
                format!("the id `{id}` is used twice in `{key}`"),
                format!(
                    "give this record its own id, e.g. `{}`",
                    record_id(kind_key, &format!("{id} {place}"))
                ),
            ),
            Some(id) => seen.push(id.clone()),
        }
        if let Some(kind) = kind {
            for (problem, fix) in record_faults(kind, entry, people, samples) {
                push(problem, fix);
            }
        }
    }
}
