//! The closed list `data/test-cfg.toml`: names of rustc cfgs and the repos that may switch each one on.

use std::collections::BTreeSet;

/// The data of the tool (a test or a run may name another file).
pub const DATA: &str = include_str!("../../../../data/test-cfg.toml");

/// One entry of the closed list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The cfg (`[a-z][a-z0-9_]{0,63}`).
    pub name: String,
    /// The repos (`OWNER/NAME`) that may switch it on.
    pub repos: Vec<String>,
}

fn name_ok(name: &str) -> bool {
    name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Parses the list. A bad name, a repeated name, a repo that is not `OWNER/NAME` or an empty repo list is an error (the whole file is refused).
///
/// # Errors
/// The cause as text.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let doc: toml::Table = text.parse().map_err(|e| format!("not TOML: {e}"))?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for c in doc
        .get("cfg")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = c
            .get("name")
            .and_then(toml::Value::as_str)
            .unwrap_or_default();
        if !name_ok(name) {
            return Err(format!("bad cfg name {name:?}"));
        }
        if !seen.insert(name.to_string()) {
            return Err(format!("repeated cfg name {name}"));
        }
        let repos: Vec<String> = c
            .get("repos")
            .and_then(toml::Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(toml::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if repos.is_empty()
            || repos
                .iter()
                .any(|r| r.split('/').count() != 2 || r.contains(char::is_whitespace))
        {
            return Err(format!(
                "cfg {name}: repos must be a non-empty list of OWNER/NAME"
            ));
        }
        out.push(Entry {
            name: name.to_string(),
            repos,
        });
    }
    Ok(out)
}
