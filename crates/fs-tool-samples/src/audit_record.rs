//! Pattern: Specification (the faults of ONE record of an existing sample file: each field against its kind by the shared rules, a named
//! file, a reference to a person, a missing required field), each as a problem and its fix.

use std::path::Path;

use toml::Table;

use crate::audit_file::file_problem;
use crate::audit_value::{sentence, value_of};
use crate::rules::{field_fault, missing_required, Fault};
use crate::{SheetKind, Value};

/// The faults of the record `entry` of `kind`; `people` are the sample people of the file, `samples` the folder of its files.
pub(crate) fn record_faults(
    kind: &SheetKind,
    entry: &Table,
    people: &[String],
    samples: &Path,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (name, raw) in entry.iter().filter(|(name, _)| name.as_str() != "id") {
        let Some(value) = value_of(raw) else {
            out.push(sentence(kind, name, &Fault::Shape, raw));
            continue;
        };
        if let Some(fault) = field_fault(kind, name, &value) {
            out.push(sentence(kind, name, &fault, raw));
            continue;
        }
        if let Value::File(file) = &value {
            out.extend(file_problem(samples, file));
            out.push((
                format!("field `{name}` names the file `{file}`: the object host cannot store bytes yet and refuses every file"),
                "leave the file out until the host stores bytes".into(),
            ));
        }
        let to_person = kind
            .field(name)
            .is_some_and(|f| f.target.as_deref() == Some("Person"));
        if to_person {
            for word in value
                .words()
                .unwrap_or_default()
                .iter()
                .filter(|w| !people.contains(w))
            {
                out.push((
                    format!("field `{name}` names `{word}`, who is no sample person of the file"),
                    format!("add `{word}` to `people = [..]` or name a sample person"),
                ));
            }
        }
    }
    for field in missing_required(kind, &|name| entry.contains_key(name)) {
        out.push((
            format!(
                "the required field `{}` ({}) is missing",
                field.name, field.basic
            ),
            format!("add `{}`", field.name),
        ));
    }
    out
}
