//! The cache: an answer is reused while it can still be true, and revalidated by its ETag afterwards.
//!
//! Pattern: Proxy (caching) – keyed by the FULL path (the full head sha is in it), never by a branch name or a short sha. How long an answer
//! lives depends on what can change: a run list whose runs are all finished cannot change for an exact head, a running one and a branch head can.
//! A `fresh` request is never served from the cache without a conditional call.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::outcome::Stop;
use crate::reader::{Answer, ReaderProfile, Request, Source, Via, Wall};

#[derive(Serialize, Deserialize)]
struct Entry {
    at: u64,
    etag: Option<String>,
    finished: bool,
    body: String,
}

pub struct Cached<'a, S: Source> {
    pub inner: S,
    pub dir: PathBuf,
    pub profile: &'a ReaderProfile,
    pub wall: &'a dyn Wall,
}

/// The file name of a path: letters, digits and `-_.` stay, everything else becomes `_`; long names are cut with their length kept.
fn file_of(path: &str) -> String {
    let safe: String = path
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!(
        "{}.toml",
        safe.chars().take(180).collect::<String>() + &format!("-{}", path.len())
    )
}

/// Is every run of a run list finished (and is there at least one)? Anything that is not a run list is not "finished".
fn all_finished(path: &str, body: &str) -> bool {
    if !path.contains("/actions/runs") {
        return false;
    }
    let Ok(doc) = serde_json::from_str::<serde_json::Value>(body) else {
        return false;
    };
    let runs = doc["workflow_runs"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    !runs.is_empty() && runs.iter().all(|r| r["status"] == "completed")
}

impl<S: Source> Cached<'_, S> {
    fn ttl(&self, e: &Entry, path: &str) -> u64 {
        if e.finished {
            self.profile.cache_finished
        } else if path.contains("/actions/runs")
            || path.contains("/git/ref")
            || path.contains("/branches")
        {
            self.profile.cache_running
        } else {
            self.profile.cache_other
        }
    }

    fn read(&self, path: &str) -> Option<Entry> {
        toml::from_str(&fs::read_to_string(self.dir.join(file_of(path))).ok()?).ok()
    }

    fn write(&self, path: &str, e: &Entry) {
        if let Ok(text) = toml::to_string(e) {
            drop(fs::create_dir_all(&self.dir));
            drop(fs::write(self.dir.join(file_of(path)), text));
        }
    }
}

impl<S: Source> Source for Cached<'_, S> {
    fn get(&self, request: &Request, _etag: Option<&str>) -> Result<Answer, Stop> {
        // a path that carries a secret is never kept (our own callers never build one)
        if request.path.to_ascii_lowercase().contains("token") {
            return self.inner.get(request, None);
        }
        let now = self.wall.secs();
        let held = self.read(&request.path);
        if let Some(e) = held
            .as_ref()
            .filter(|e| !request.fresh && now.saturating_sub(e.at) < self.ttl(e, &request.path))
        {
            return Ok(Answer {
                status: 200,
                etag: e.etag.clone(),
                body: e.body.clone(),
                via: Via::Hit,
                ..Answer::default()
            });
        }
        let tag = held.as_ref().and_then(|e| e.etag.as_deref());
        let mut answer = self.inner.get(request, tag)?;
        match (answer.status, held) {
            (304, Some(e)) => {
                self.write(&request.path, &Entry { at: now, ..e });
                let e = self
                    .read(&request.path)
                    .ok_or_else(|| Stop::red("github cache: entry lost after a 304"))?;
                answer.status = 200;
                answer.body = e.body;
                answer.etag = e.etag;
                answer.via = Via::Revalidated;
            }
            (200, _) => {
                let finished = all_finished(&request.path, &answer.body);
                self.write(
                    &request.path,
                    &Entry {
                        at: now,
                        etag: answer.etag.clone(),
                        finished,
                        body: answer.body.clone(),
                    },
                );
            }
            _ => {}
        }
        Ok(answer)
    }
}
