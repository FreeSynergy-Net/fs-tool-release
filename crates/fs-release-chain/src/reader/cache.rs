//! The cache: an answer is reused while it can still be true, and revalidated by its `ETag` afterwards.
//!
//! Pattern: Proxy (caching) – keyed by the FULL path (the full head sha is in it), never by a branch name or a short sha. How long an answer
//! lives depends on what can change: a run list whose runs are all finished cannot change for an exact head, a running one and a branch head can.
//! A `fresh` request is never served from the cache without a conditional call.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::reader::{Answer, ReaderProfile, Request, Source, Via, Wall};
use fs_tool_sys::outcome::Stop;

#[derive(Serialize, Deserialize)]
struct Entry {
    /// The full path this answer belongs to; a file whose path differs is a miss (a collision can never serve another's answer).
    path: String,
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

/// The file name of a path: the sha256 of the FULL path in hex, so two paths never share a file.
fn file_of(path: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(path.as_bytes());
    let mut name = String::with_capacity(70);
    for b in digest {
        write!(name, "{b:02x}").expect("writing to a String cannot fail");
    }
    name.push_str(".toml");
    name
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
        let e: Entry =
            toml::from_str(&fs::read_to_string(self.dir.join(file_of(path))).ok()?).ok()?;
        (e.path == path).then_some(e)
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
                        path: request.path.clone(),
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
