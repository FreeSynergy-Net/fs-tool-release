//! Pattern: Adapter + Guard (the GitHub API sits behind the small trait [`GitHubApi`], so tests use a fake; [`VerifiedOn::verified_on`] is fail closed).
//!
//! K3 of a `semver-skip` line: the publisher CI job named in `checked-in=` must have concluded `success` on the commit of the tag being indexed. Missing, running, not success,
//! unreadable, or a job of another repo than the tag's = RED.

use std::process::Command;

use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;

use crate::skip::CheckedIn;

/// Reads one GitHub API path (`repos/<owner>/<repo>/...`) and returns the JSON text.
pub trait GitHubApi {
    /// # Errors
    /// The call fails or cannot be started.
    fn get(&self, path: &str) -> Result<String>;
}

/// The real thing: `<cmd> api <path>` (the `gh` CLI, `GH_TOKEN` in the environment, as [`crate::ci`] does).
pub struct Gh {
    pub cmd: String,
}

impl GitHubApi for Gh {
    fn get(&self, path: &str) -> Result<String> {
        let out = Command::new(&self.cmd)
            .args(["api", path])
            .output()
            .with_context(|| format!("cannot start `{}`", self.cmd))?;
        ensure!(
            out.status.success(),
            "`{} api {path}` failed: {}",
            self.cmd,
            String::from_utf8_lossy(&out.stderr).trim()
        );
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }
}

fn list<'v>(json: &'v Value, key: &str, what: &str) -> Result<&'v Vec<Value>> {
    let all = json[key]
        .as_array()
        .with_context(|| format!("{what} not readable: no `{key}`"))?;
    ensure!(
        json["total_count"].as_u64() == Some(all.len() as u64),
        "{what}: not all read (total_count differs from the {} read)",
        all.len()
    );
    Ok(all)
}

/// The check of a `checked-in=` job: the index gate's own extension of the allow list's [`CheckedIn`].
pub trait VerifiedOn {
    /// Tells whether the job concluded `success` in every run of the workflow on the tag at `commit`.
    ///
    /// # Errors
    /// Another repo than `source_repo`, the API is unreadable, no run of the workflow on the tag, a run not completed, no job of that name, or a job that is not `success`.
    fn verified_on(
        &self,
        api: &dyn GitHubApi,
        source_repo: &str,
        commit: &str,
        tag: &str,
    ) -> Result<()>;
}

impl VerifiedOn for CheckedIn {
    fn verified_on(
        &self,
        api: &dyn GitHubApi,
        source_repo: &str,
        commit: &str,
        tag: &str,
    ) -> Result<()> {
        let who = format!("checked-in {self}");
        ensure!(
            self.repo == source_repo,
            "{who}: names another repo than the tag's ({source_repo}); the job result is only meaningful at this commit"
        );
        let runs: Value = serde_json::from_str(&api.get(&format!(
            "repos/{}/actions/runs?head_sha={commit}&event=push&per_page=100",
            self.repo
        ))?)
        .with_context(|| format!("{who}: runs not readable"))?;
        let mine: Vec<&Value> = list(&runs, "workflow_runs", "runs")?
            .iter()
            .filter(|r| {
                r["name"] == self.workflow.as_str()
                    && r["head_branch"] == tag
                    && r["head_sha"] == commit
            })
            .collect();
        ensure!(
            !mine.is_empty(),
            "{who}: no run of `{}` on the tag `{tag}` at commit {commit}",
            self.workflow
        );
        for run in mine {
            let id = run["id"]
                .as_u64()
                .with_context(|| format!("{who}: run without an id"))?;
            let jobs: Value = serde_json::from_str(&api.get(&format!(
                "repos/{}/actions/runs/{id}/jobs?per_page=100",
                self.repo
            ))?)
            .with_context(|| format!("{who}: jobs of run {id} not readable"))?;
            let named: Vec<&Value> = list(&jobs, "jobs", "jobs")?
                .iter()
                .filter(|j| j["name"] == self.job.as_str())
                .collect();
            ensure!(
                !named.is_empty(),
                "{who}: run {id} has no job `{}`",
                self.job
            );
            for j in named {
                if !(j["status"] == "completed" && j["conclusion"] == "success") {
                    bail!(
                        "{who}: job `{}` of run {id} is {}/{}, not success",
                        self.job,
                        j["status"].as_str().unwrap_or("?"),
                        j["conclusion"].as_str().unwrap_or("-")
                    );
                }
            }
        }
        Ok(())
    }
}
