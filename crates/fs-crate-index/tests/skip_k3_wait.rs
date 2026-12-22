//! Pattern: none (test: a job of the tag's CI that is still running is waited for, bounded, never red at once; a red job and a running job when the patience is
//! spent stay RED). The index run of 22.12. (interfaces 0.8.0) went red because the tag's `semver` job had not finished yet.

use std::cell::Cell;

use anyhow::{anyhow, Result};
use fs_crate_index::ci_job::{GitHubApi, VerifiedOn};
use fs_crate_index::CheckedIn;

const RUN: &str = r#"{"total_count":1,"workflow_runs":[{"id":7,"name":"check","head_branch":"v0.1.0","head_sha":"abc"}]}"#;

/// Pattern: Test Double (the job is `in_progress` for the first looks, then `completed`; `patience` looks may be waited).
struct Slow {
    looks: Cell<u32>,
    running_for: u32,
    patience: Cell<u32>,
    then: &'static str,
}

impl GitHubApi for Slow {
    fn get(&self, path: &str) -> Result<String> {
        let key = path.split('?').next().unwrap();
        if key.ends_with("/runs") {
            return Ok(RUN.to_string());
        }
        if key.ends_with("/jobs") {
            let n = self.looks.get() + 1;
            self.looks.set(n);
            let (status, conclusion) = if n <= self.running_for {
                ("in_progress", "null".to_string())
            } else {
                ("completed", format!("\"{}\"", self.then))
            };
            return Ok(format!(
                r#"{{"total_count":1,"jobs":[{{"name":"semver-all","status":"{status}","conclusion":{conclusion}}}]}}"#
            ));
        }
        Err(anyhow!("boom {path}"))
    }

    fn wait_a_little(&self) -> bool {
        let left = self.patience.get();
        if left == 0 {
            return false;
        }
        self.patience.set(left - 1);
        true
    }
}

fn verify(a: &Slow) -> Result<()> {
    CheckedIn::parse("o/r/check/semver-all")
        .unwrap()
        .verified_on(a, "o/r", "abc", "v0.1.0")
}

fn slow(running_for: u32, patience: u32, then: &'static str) -> Slow {
    Slow {
        looks: Cell::new(0),
        running_for,
        patience: Cell::new(patience),
        then,
    }
}

#[test]
fn a_running_job_is_waited_for_and_then_judged() {
    let a = slow(3, 10, "success");
    assert!(verify(&a).is_ok());
    assert_eq!(
        a.looks.get(),
        4,
        "three looks at a running job, the fourth is the answer"
    );
    let a = slow(2, 10, "failure");
    let e = verify(&a).unwrap_err().to_string();
    assert!(e.contains("completed/failure, not success"), "{e}");
}

#[test]
fn a_job_that_stays_running_is_red_when_the_patience_is_spent() {
    let a = slow(100, 3, "success");
    let e = verify(&a).unwrap_err().to_string();
    assert!(e.contains("in_progress"), "{e}");
    assert_eq!(a.looks.get(), 4, "one look and three waits");
}

#[test]
fn without_patience_a_running_job_is_the_final_answer_as_before() {
    let a = slow(100, 0, "success");
    assert!(verify(&a).is_err());
    assert_eq!(a.looks.get(), 1);
}
