//! Pattern: Specification – the day limit of ref updates per repo, as data (`data/push-limit.toml`), and the count of what a repo already had today.
//!
//! EVERY ref update counts (a branch push, the ff of `main`, a delete, a tag): the count is the larger of what GitHub's event list says for the UTC day and what this tool wrote
//! into its own update log. Events lag a few minutes, so the log is the floor and the events are never the only source.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    per_repo_per_day: u32,
    #[serde(default)]
    repo: BTreeMap<String, u32>,
}

/// The limit and its per-repo overrides.
#[derive(Debug)]
pub struct Limit {
    default: u32,
    repo: BTreeMap<String, u32>,
}

impl Limit {
    /// Reads `data/push-limit.toml`.
    ///
    /// # Errors
    /// Text that is not the expected TOML, or a limit of zero.
    pub fn parse(text: &str) -> Result<Limit, String> {
        let f: File =
            toml::from_str(text).map_err(|e| format!("push-limit.toml does not parse: {e}"))?;
        if f.per_repo_per_day == 0 || f.repo.values().any(|n| *n == 0) {
            return Err(
                "a limit of zero would stop every landing: say it in the go file instead"
                    .to_string(),
            );
        }
        Ok(Limit {
            default: f.per_repo_per_day,
            repo: f.repo,
        })
    }

    /// The limit of `repo` (name without owner).
    #[must_use]
    pub fn of(&self, repo: &str) -> u32 {
        self.repo.get(repo).copied().unwrap_or(self.default)
    }
}

/// The ref updates the event list of a repo shows for `day` (`YYYY-MM-DD`): one per (ref, sha) of a push, a branch or tag creation without a push of the same ref, and a deletion.
///
/// # Errors
/// Text that is not JSON.
pub fn updates_in_events(events: &str, day: &str) -> Result<usize, String> {
    // `gh api --paginate` prints one JSON list per page, one after the other: read a stream of values and flatten the lists.
    let mut list: Vec<Value> = Vec::new();
    for value in serde_json::Deserializer::from_str(events).into_iter::<Value>() {
        match value.map_err(|e| format!("the event list does not parse: {e}"))? {
            Value::Array(page) => list.extend(page),
            other => list.push(other),
        }
    }
    let mut pushed: BTreeSet<(String, String)> = BTreeSet::new();
    let mut created: BTreeSet<String> = BTreeSet::new();
    let mut deleted: BTreeSet<String> = BTreeSet::new();
    for e in &list {
        if !e["created_at"].as_str().is_some_and(|t| t.starts_with(day)) {
            continue;
        }
        let p = &e["payload"];
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        match e["type"].as_str().unwrap_or_default() {
            "PushEvent" => {
                pushed.insert((text(&p["ref"]), text(&p["head"])));
            }
            "CreateEvent" if matches!(p["ref_type"].as_str(), Some("branch" | "tag")) => {
                let kind = if p["ref_type"] == "tag" {
                    "tags"
                } else {
                    "heads"
                };
                created.insert(format!("refs/{kind}/{}", text(&p["ref"])));
            }
            "DeleteEvent" => {
                deleted.insert(text(&p["ref"]));
            }
            _ => {}
        }
    }
    let pushed_refs: BTreeSet<&str> = pushed.iter().map(|(r, _)| r.as_str()).collect();
    let bare_creates = created
        .iter()
        .filter(|r| !pushed_refs.contains(r.as_str()))
        .count();
    Ok(pushed.len() + bare_creates + deleted.len())
}

/// The updates the own log shows for `day`: one line per update, `<UTC time> <repo> <ref> <sha>`.
#[must_use]
pub fn updates_in_log(log: &str, day: &str, repo: &str) -> usize {
    log.lines()
        .filter(|l| {
            let mut w = l.split_whitespace();
            w.next().is_some_and(|t| t.starts_with(day)) && w.next() == Some(repo)
        })
        .count()
}

/// Stops a landing that needs `needed` updates when fewer than that are left today.
///
/// # Errors
/// The words of the stop: how many were used, the limit, and what the landing needs.
pub fn room(used: usize, limit: u32, needed: u32) -> Result<(), String> {
    let left = (limit as usize).saturating_sub(used);
    if left >= needed as usize {
        Ok(())
    } else {
        Err(format!(
            "{used} of {limit} ref updates used today, the landing needs {needed}"
        ))
    }
}
