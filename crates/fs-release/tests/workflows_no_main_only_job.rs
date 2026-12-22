//! Pattern: none (test). CI load R1 (Advisor4 N1): main runs no CI after a fast-forward, so a job that only a push of `main` runs would never run before a landing.
//! No job of the CI workflows may carry a job-level `if:` that names main (`refs/heads/main`, `github.ref_name == 'main'`); a job that is skipped on a branch by its own `if:` is
//! only allowed when the condition does not look at the branch.

use std::fs;
use std::path::Path;

use serde_norway::Value;

const CI_FILES: [&str; 6] = [
    "check.yml",
    "_windows-check.yml",
    "ci.yml",
    "lint.yml",
    "branch-ci.yml",
    "blueprint-e2e.yml",
];

fn main_only(condition: &str) -> bool {
    condition.contains("refs/heads/main")
        || condition.contains("ref_name == 'main'")
        || condition.contains("ref_name == \"main\"")
}

fn offenders(text: &str) -> Vec<String> {
    let w: Value = serde_norway::from_str(text).unwrap();
    let mut out = Vec::new();
    if let Some(jobs) = w["jobs"].as_mapping() {
        for (name, job) in jobs {
            if let Some(c) = job["if"]
                .as_str()
                .or_else(|| job["if"].as_bool().map(|_| ""))
            {
                if main_only(c) {
                    out.push(format!("{}: {c}", name.as_str().unwrap_or("?")));
                }
            }
        }
    }
    out
}

#[test]
fn no_ci_job_runs_only_on_main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    for f in CI_FILES {
        let text = fs::read_to_string(dir.join(f)).unwrap();
        assert_eq!(offenders(&text), Vec::<String>::new(), "{f}");
    }
}

#[test]
fn the_check_finds_a_main_only_job_and_leaves_an_input_condition_alone() {
    let bad = "jobs:\n  a:\n    if: github.ref == 'refs/heads/main'\n    runs-on: x\n";
    assert_eq!(offenders(bad).len(), 1);
    let ok = "jobs:\n  a:\n    if: inputs.msrv != ''\n    runs-on: x\n";
    assert_eq!(offenders(ok), Vec::<String>::new());
}
