//! The budget gate: a REAL call is delayed when the known budget is below the floor.
//!
//! Pattern: Proxy (protection) – it sits directly above the raw source, so a cache hit is never gated; the remaining budget comes from the
//! headers of every answer and is kept in `budget.toml` of the state folder, so the next process knows it too.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::reader::{Answer, ReaderProfile, Request, Source, Wall};
use fs_tool_sys::outcome::Stop;

const FILE: &str = "budget.toml";

/// What the last answer said about the budget.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Known {
    pub remaining: u32,
    pub reset: u64,
}

/// Reads the known budget (none when there is no note).
#[must_use]
pub fn known(dir: &Path) -> Option<Known> {
    toml::from_str(&fs::read_to_string(dir.join(FILE)).ok()?).ok()
}

/// A path that costs no budget (`rate_limit`).
fn free(path: &str) -> bool {
    path == "rate_limit"
}

pub struct Gated<'a, S: Source> {
    pub inner: S,
    pub dir: PathBuf,
    pub profile: &'a ReaderProfile,
    pub wall: &'a dyn Wall,
}

impl<S: Source> Source for Gated<'_, S> {
    fn get(&self, request: &Request, etag: Option<&str>) -> Result<Answer, Stop> {
        let now = self.wall.secs();
        if !free(&request.path) {
            if let Some(k) = known(&self.dir).filter(|k| k.reset > now) {
                // a conditional call that ends in 304 costs nothing, but a refusal must not guess: below the floor even it waits
                if k.remaining < self.profile.floor {
                    return Err(Stop::halt(
                        "github-budget",
                        format!(
                            "{} calls left, the floor is {}; no answer yet, retry-after={}",
                            k.remaining,
                            self.profile.floor,
                            k.reset - now
                        ),
                    ));
                }
            }
        }
        let answer = self.inner.get(request, etag)?;
        if let (Some(remaining), Some(reset)) = (answer.remaining, answer.reset) {
            let note = Known { remaining, reset };
            if let Ok(text) = toml::to_string(&note) {
                drop(fs::create_dir_all(&self.dir));
                drop(fs::write(self.dir.join(FILE), text));
            }
        }
        Ok(answer)
    }
}
