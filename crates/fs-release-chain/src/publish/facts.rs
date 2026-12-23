//! Pattern: Facade – every GitHub READ of the publish, all through the counted, cached reader; each answer is a [`Fact`] (yes / no / unknown).

use std::path::Path;

use base64::Engine;
use serde::Deserialize;

use super::{Fact, Settings};
use crate::reader::{self, ReaderProfile, Request, Wall};
use crate::status::words::Words;
use fs_tool_sys::sys::Runner;

/// One workflow run, as far as the publish needs it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RunInfo {
    pub id: u64,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub conclusion: Option<String>,
    #[serde(default)]
    pub html_url: String,
}

#[derive(Deserialize)]
struct RunList {
    workflow_runs: Vec<RunInfo>,
}

#[derive(Deserialize)]
struct FileAnswer {
    content: String,
}

#[derive(Deserialize)]
struct ReleaseInfo {
    #[serde(default)]
    draft: bool,
}

/// The reads of one publish: the reader's stack and the words for the reasons of a failed read.
pub struct Facts<'a> {
    pub runner: &'a dyn Runner,
    pub profile: &'a ReaderProfile,
    pub wall: &'a dyn Wall,
    pub dir: &'a Path,
    pub session: &'a str,
    pub words: &'a Words,
}

impl Facts<'_> {
    fn get(&self, request: &Request) -> Result<String, String> {
        let path = request.path.as_str();
        let answer = reader::read(
            self.runner,
            self.profile,
            self.wall,
            self.dir,
            self.session,
            request,
        )
        .map_err(|e| self.words.fill("read.failed", &[path, &format!("{e:?}")]))?;
        if answer.status == 200 {
            Ok(answer.body)
        } else {
            let status = self
                .words
                .fill("read.status", &[&answer.status.to_string()]);
            Err(self.words.fill("read.failed", &[path, &status]))
        }
    }

    fn json<T: for<'d> Deserialize<'d>>(&self, request: &Request) -> Result<T, String> {
        let body = self.get(request)?;
        serde_json::from_str(&body).map_err(|e| {
            let why = self.words.fill("read.bad-answer", &[&e.to_string()]);
            self.words.fill("read.failed", &[&request.path, &why])
        })
    }

    /// The list file of the Repository at its branch (decoded text).
    ///
    /// # Errors
    /// A sentence when the file cannot be read or decoded.
    pub fn list_text(&self, s: &Settings) -> Result<String, String> {
        let path = format!(
            "repos/{}/contents/{}?ref={}",
            s.repository, s.list_file, s.git_ref
        );
        let file: FileAnswer = self.json(&Request::fresh(path.as_str()))?;
        let compact: String = file.content.split_whitespace().collect();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(compact)
            .map_err(|e| self.words.fill("read.failed", &[&path, &e.to_string()]))?;
        String::from_utf8(bytes)
            .map_err(|e| self.words.fill("read.failed", &[&path, &e.to_string()]))
    }

    /// The newest runs of a workflow, newest first.
    ///
    /// # Errors
    /// A sentence when the list cannot be read.
    pub fn runs(
        &self,
        s: &Settings,
        slug: &str,
        workflow: &str,
        on_branch: bool,
    ) -> Result<Vec<RunInfo>, String> {
        self.runs_where(s, slug, workflow, on_branch, None)
    }

    fn runs_where(
        &self,
        s: &Settings,
        slug: &str,
        workflow: &str,
        on_branch: bool,
        status: Option<&str>,
    ) -> Result<Vec<RunInfo>, String> {
        let branch = if on_branch {
            format!("&branch={}", s.git_ref)
        } else {
            String::new()
        };
        let status = status.map_or_else(String::new, |v| format!("&status={v}"));
        let path = format!(
            "repos/{slug}/actions/workflows/{workflow}/runs?per_page={}{branch}{status}",
            s.runs_per_page
        );
        let list: RunList = self.json(&Request::fresh(path.as_str()))?;
        Ok(list.workflow_runs)
    }

    /// Whether a publish run of the Repository is still going: asked by STATUS (one read per state of `in-flight`), so a run that is
    /// older than the newest page of runs is still seen.
    ///
    /// # Errors
    /// A sentence when a list cannot be read (never taken as "nothing in flight").
    pub fn publish_in_flight(&self, s: &Settings) -> Result<Fact, String> {
        for status in &s.in_flight {
            let runs = self.runs_where(s, &s.repository, &s.workflow, false, Some(status))?;
            if let Some(r) = runs.into_iter().find(|r| s.in_flight.contains(&r.status)) {
                return Ok(Fact::Yes(r.html_url));
            }
        }
        Ok(Fact::No)
    }

    /// The newest signing run of the catalog on the branch.
    ///
    /// # Errors
    /// A sentence when the list cannot be read or has no run (unknown, never taken as "settled").
    pub fn newest_signing(&self, s: &Settings) -> Result<RunInfo, String> {
        let runs = self.runs(s, &s.catalog, &s.catalog_workflow, true)?;
        runs.into_iter()
            .next()
            .ok_or_else(|| self.words.fill("read.no-runs", &[&s.catalog_workflow]))
    }

    /// Whether a repo of the list has a published release (a draft does not count).
    #[must_use]
    pub fn has_release(&self, s: &Settings, name: &str) -> Fact {
        let path = format!(
            "repos/{}/{name}/releases?per_page={}",
            s.owner(),
            s.releases_per_page
        );
        match self.json::<Vec<ReleaseInfo>>(&Request::of(path)) {
            Err(e) => Fact::Unknown(e),
            Ok(list) if list.iter().any(|r| !r.draft) => Fact::Yes(String::new()),
            Ok(_) => Fact::No,
        }
    }
}
