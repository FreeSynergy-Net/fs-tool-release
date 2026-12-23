//! The counter: one record per ask, whether it came from the cache or the network.
//!
//! Pattern: Decorator (records the ask and its way, passes the answer on unchanged). Operational state, not user data: TOML records, one file
//! per hour, in a private folder (card: they become objects of a kind `github-call` with the object layer). A record never holds a secret:
//! the reader has none, and only the path, the session name and numbers are written.

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::reader::{Answer, Request, Source, Wall};
use fs_tool_sys::outcome::Stop;

pub struct Counted<'a, S: Source> {
    pub inner: S,
    pub dir: PathBuf,
    pub session: String,
    pub wall: &'a dyn Wall,
}

/// `Owner/name` of a `repos/Owner/name/...` path, else `-`.
fn repo_of(path: &str) -> String {
    let mut parts = path.strip_prefix("repos/").unwrap_or("").split('/');
    match (parts.next(), parts.next()) {
        (Some(o), Some(n)) if !o.is_empty() && !n.is_empty() => {
            format!("{o}/{}", n.split('?').next().unwrap_or(n))
        }
        _ => "-".to_owned(),
    }
}

/// A short word for what is read: `runs`, `ref`, `release`, `rate_limit`, `other`.
fn kind_of(path: &str) -> &'static str {
    if path.contains("/actions/runs") {
        "runs"
    } else if path.contains("/git/ref") || path.contains("/branches") {
        "ref"
    } else if path.contains("/releases") {
        "release"
    } else if path == "rate_limit" {
        "rate_limit"
    } else {
        "other"
    }
}

impl<S: Source> Source for Counted<'_, S> {
    fn get(&self, request: &Request, etag: Option<&str>) -> Result<Answer, Stop> {
        let result = self.inner.get(request, etag);
        let (status, via, remaining) = match &result {
            Ok(a) => (a.status.to_string(), a.via.word(), a.remaining),
            Err(_) => ("refused".to_owned(), "none", None),
        };
        let at = self.wall.secs();
        let record = format!(
            "[[call]]\nat = {at}\nsession = {:?}\nrepo = {:?}\nkind = {:?}\nvia = {via:?}\nstatus = {status:?}\nremaining = {}\n\n",
            self.session,
            repo_of(&request.path),
            kind_of(&request.path),
            remaining.map_or(-1, i64::from),
        );
        drop(fs::create_dir_all(&self.dir));
        let file = self.dir.join(format!("calls-{}.toml", at / 3600));
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(file) {
            drop(f.write_all(record.as_bytes()));
        }
        result
    }
}

/// Counts of one hour file: `(session, repo, via) -> number`, as sorted lines `session repo via count`.
#[must_use]
pub fn summary(dir: &Path, hour: u64) -> Vec<String> {
    let Ok(text) = fs::read_to_string(dir.join(format!("calls-{hour}.toml"))) else {
        return Vec::new();
    };
    let Ok(doc) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let mut counts: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for call in doc
        .get("call")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let get = |k: &str| call.get(k).and_then(toml::Value::as_str).unwrap_or("-");
        *counts
            .entry(format!("{} {} {}", get("session"), get("repo"), get("via")))
            .or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect()
}
