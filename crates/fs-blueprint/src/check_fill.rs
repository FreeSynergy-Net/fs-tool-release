//! Pattern: Strategy (the kind `fill` of `check_layout::Description`).
//!
//! A fill names a template of the forms host and gives it words (`fs-forms-exchange` `read_fill.rs`); the host expands it into an ordinary description.
//! Limits, said honestly: the blueprint has no templates, so whether `uses` names one that exists, whether `[param]` gives what it asks for and whether the
//! `[[op]]` list applies is the host's to judge.

use crate::check_layout::{range_spelling_ok, Description, FORMAT_KNOWN};

pub(crate) struct Fill;

impl Description for Fill {
    fn kind(&self) -> &'static str {
        "fill"
    }

    fn required(&self) -> &'static [&'static str] {
        &["uses", "id", "extends"]
    }

    fn known(&self) -> &'static [&'static str] {
        &[
            "schema", "kind", "uses", "id", "extends", "param", "op", "message", "sample",
        ]
    }

    fn body(&self, doc: &toml::Table) -> Option<String> {
        // fills exist only in the newest format (the host: `format-old`)
        if doc.get("schema").and_then(toml::Value::as_integer) != Some(FORMAT_KNOWN) {
            return Some("schema-unsupported".to_string());
        }
        let uses = doc
            .get("uses")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        if !range_spelling_ok(uses) {
            return Some(format!("range-invalid {uses}"));
        }
        let words = doc.get("param").is_none_or(|p| {
            p.as_table()
                .is_some_and(|t| t.values().all(toml::Value::is_str))
        });
        if !words {
            return Some("type param".to_string());
        }
        ["op", "message"]
            .into_iter()
            .find(|list| {
                doc.get(*list).is_some_and(|v| {
                    v.as_array()
                        .is_none_or(|a| !a.iter().all(toml::Value::is_table))
                })
            })
            .map(|list| format!("type {list}"))
    }
}
