//! The words of the reader: a read, an answer, the way it came, the source and the clock.
//!
//! Pattern: Value Object (plain values; the layers are decorators of [`Source`]).

use fs_tool_sys::outcome::Stop;

/// One read: the REST path below `repos/` or `rate_limit`, e.g. `repos/Owner/name/actions/runs?head_sha=<full sha>&per_page=100`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub path: String,
    /// The caller decides on this answer (the `ff` decision): a cached answer is never used without revalidation (a 304 confirms it).
    pub fresh: bool,
}

impl Request {
    /// A read that may come from the cache.
    #[must_use]
    pub fn of(path: impl Into<String>) -> Request {
        Request {
            path: path.into(),
            fresh: false,
        }
    }

    /// The same read that must be confirmed by GitHub before it is used.
    #[must_use]
    pub fn fresh(path: impl Into<String>) -> Request {
        Request {
            path: path.into(),
            fresh: true,
        }
    }
}

/// How an answer reached the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Via {
    /// A real call, answered with a body.
    #[default]
    Network,
    /// The cache, no call.
    Hit,
    /// A conditional call that GitHub answered with 304: the cached body, no budget spent.
    Revalidated,
}

impl Via {
    /// The word written to the records.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Via::Network => "network",
            Via::Hit => "hit",
            Via::Revalidated => "revalidated",
        }
    }
}

/// What GitHub said (status, validator, body, what is left of the budget).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    /// HTTP status: 200 answered, 304 not modified, 403/429 limit, other = a failure.
    pub status: u16,
    pub etag: Option<String>,
    pub body: String,
    /// `X-RateLimit-Remaining`, when the answer carried it.
    pub remaining: Option<u32>,
    /// `X-RateLimit-Reset` as unix seconds, when the answer carried it.
    pub reset: Option<u64>,
    pub via: Via,
}

/// Where answers come from: one read, optionally a conditional one (`etag` becomes `If-None-Match`).
pub trait Source {
    /// # Errors
    /// [`Stop::Red`] when the read cannot be made at all, or a gate delays it (the line says `retry-after=<seconds>`).
    fn get(&self, request: &Request, etag: Option<&str>) -> Result<Answer, Stop>;
}

/// The wall clock as unix seconds (a test fixes it).
pub trait Wall {
    fn secs(&self) -> u64;
}

/// The real wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemWall;

impl Wall for SystemWall {
    fn secs(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

/// The session name for the records: `FS_SESSION`, else `unknown` (attribution only, never a right).
#[must_use]
pub fn session_name() -> String {
    std::env::var("FS_SESSION")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "unknown".to_owned())
}
