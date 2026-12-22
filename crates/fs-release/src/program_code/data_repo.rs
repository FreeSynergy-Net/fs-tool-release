//! Pattern: Specification (the family word `data-`: a data repo is no program, but is held to a STRICTER rule: no code, nothing unknown).

use std::path::Path;

use super::kinds::Kinds;
use super::model::{Finding, Signal};
use super::scan::scan;

/// Whether the repo is a data repo: the family prefix `fs-data-` WITH the hyphen (the bare program `fs-data` is none and stays under the program gate).
pub(super) fn is_data_repo(repo: &str) -> bool {
    repo.rsplit('/')
        .next()
        .is_some_and(|n| n.starts_with("fs-data-"))
}

/// A data repo (family word `data-`, rows of Advisor1 and Advisor4 22.12.2026) is no program but gets a STRICTER gate: no code of any kind (no `.rs`, no Cargo, no script, no executable)
/// and nothing unknown: only data files, licence and notice texts and CI callers. Every finding is red.
pub(super) fn check(dir: &Path, repo: &str) -> (Vec<Finding>, Vec<Signal>, String) {
    let kinds = Kinds::embedded();
    let counts = scan(dir, &kinds);
    let mut out: Vec<Finding> = Vec::new();
    out.extend(
        counts
            .unreadable
            .iter()
            .map(|f| Finding::error(f, "cannot be read (never green)")),
    );
    for (f, why) in &counts.forbidden {
        out.push(Finding::red(f, why.reason()));
    }
    for f in counts.unknown.iter().filter(|f| !kinds.is_data_file(f)) {
        out.push(Finding::red(
            f,
            "a data repo holds only data files, licence and notice texts and CI callers: this file is none of them",
        ));
    }
    let line = if out.is_empty() {
        format!("program-code: {repo} data repo clean (family `data-`: no code, only data)")
    } else {
        format!(
            "program-code: {repo} data repo: {} file(s) a data repo may not hold",
            out.len()
        )
    };
    (out, Vec::new(), line)
}
