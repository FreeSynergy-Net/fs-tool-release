//! Pattern: none (test: K3 of a skip: the named publisher CI job must be `success` at the tag commit; every other state is RED).

use std::collections::HashMap;

use anyhow::{anyhow, Result};
use fs_crate_index::ci_job::GitHubApi;
use fs_crate_index::ci_job::VerifiedOn;
use fs_crate_index::CheckedIn;

pub struct Fake(pub HashMap<String, String>);

impl GitHubApi for Fake {
    fn get(&self, path: &str) -> Result<String> {
        let key = path.split('?').next().unwrap();
        // like the real API: the runs are asked for exactly one commit
        if key.ends_with("/runs") && !path.contains("head_sha=abc") {
            return Err(anyhow!(
                "runs of any commit are not what K3 asks for: {path}"
            ));
        }
        self.0
            .get(key)
            .cloned()
            .ok_or_else(|| anyhow!("boom {path}"))
    }
}

#[must_use]
pub fn api(runs: &str, jobs: &str) -> Fake {
    Fake(HashMap::from([
        ("repos/o/r/actions/runs".to_string(), runs.to_string()),
        (
            "repos/o/r/actions/runs/7/jobs".to_string(),
            jobs.to_string(),
        ),
    ]))
}

pub const RUN: &str = r#"{"total_count":1,"workflow_runs":[{"id":7,"name":"check","head_branch":"v0.1.0","head_sha":"abc"}]}"#;

#[must_use]
pub fn job(status: &str, conclusion: &str) -> String {
    format!(
        r#"{{"total_count":1,"jobs":[{{"name":"semver-all","status":"{status}","conclusion":{conclusion}}}]}}"#
    )
}

fn verify(a: &Fake) -> Result<()> {
    CheckedIn::parse("o/r/check/semver-all")
        .unwrap()
        .verified_on(a, "o/r", "abc", "v0.1.0")
}

#[test]
fn a_successful_job_at_the_tag_is_green() {
    verify(&api(RUN, &job("completed", "\"success\""))).unwrap();
}

#[test]
fn a_failed_or_unfinished_or_cancelled_job_is_red() {
    for (st, co) in [
        ("completed", "\"failure\""),
        ("completed", "\"cancelled\""),
        ("completed", "\"skipped\""),
        ("in_progress", "null"),
    ] {
        assert!(verify(&api(RUN, &job(st, co))).is_err(), "{st}/{co}");
    }
}

#[test]
fn missing_run_missing_job_other_tag_other_workflow_are_red() {
    let ok = job("completed", "\"success\"");
    assert!(verify(&api(r#"{"total_count":0,"workflow_runs":[]}"#, &ok)).is_err());
    assert!(verify(&api(&RUN.replace("v0.1.0", "v0.0.9"), &ok)).is_err());
    assert!(verify(&api(&RUN.replace("check", "other"), &ok)).is_err());
    assert!(verify(&api(RUN, &ok.replace("semver-all", "x"))).is_err());
}

#[test]
fn unreadable_or_partial_answers_are_red() {
    let ok = job("completed", "\"success\"");
    assert!(verify(&Fake(HashMap::new())).is_err());
    assert!(verify(&api("not json", &ok)).is_err());
    assert!(verify(&api(RUN, "{}")).is_err());
    assert!(verify(&api(
        &RUN.replace("\"total_count\":1", "\"total_count\":2"),
        &ok
    ))
    .is_err());
}

#[test]
fn a_run_at_another_commit_is_red_even_if_the_api_returns_it() {
    let ok = job("completed", "\"success\"");
    let e = verify(&api(&RUN.replace("\"abc\"", "\"def\""), &ok)).unwrap_err();
    assert!(format!("{e:#}").contains("no run"), "{e:#}");
}

#[test]
fn a_job_of_another_repo_than_the_tag_is_red_although_that_repo_is_green() {
    let a = api(RUN, &job("completed", "\"success\""));
    let c = CheckedIn::parse("o/other/check/semver-all").unwrap();
    let e = c.verified_on(&a, "o/r", "abc", "v0.1.0").unwrap_err();
    assert!(format!("{e:#}").contains("another repo"), "{e:#}");
}
