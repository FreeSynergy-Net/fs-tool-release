//! Pattern: Template Method (second output of the walk in `render.rs`) – the status of one run as the closed JSON of the
//! run wire (NOTE-task-module-kind.md section 13a): `{run, repo, branch, head, steps[], siblings[]}`. The keys are protocol;
//! every sentence (`reason`) comes from the words file; the state and phase words are closed.

use serde::Serialize;

use crate::status::Status;

#[derive(Serialize)]
struct Wire<'a> {
    run: Option<&'a str>,
    repo: &'a str,
    branch: &'a str,
    head: Option<&'a str>,
    steps: Vec<WireStep<'a>>,
    siblings: Vec<WireSibling<'a>>,
}

#[derive(Serialize)]
struct WireStep<'a> {
    id: &'a str,
    title: &'a str,
    actor: &'a str,
    state: &'static str,
    reason: &'a str,
    phase: &'static str,
}

#[derive(Serialize)]
struct WireSibling<'a> {
    branch: &'a str,
    reason: String,
}

impl Status {
    /// The status as one line of JSON; `run` is the id of the run, `null` for a branch without a run.
    #[must_use]
    pub fn json(&self) -> String {
        let wire = Wire {
            run: self.run.as_deref(),
            repo: &self.repo,
            branch: &self.branch,
            head: self.head.as_deref(),
            steps: self
                .lines
                .iter()
                .map(|l| WireStep {
                    id: &l.id,
                    title: &l.title,
                    actor: &l.actor,
                    state: l.state.word(),
                    reason: l.state.reason().text(),
                    phase: l.phase.word(),
                })
                .collect(),
            siblings: self
                .siblings
                .iter()
                .map(|s| WireSibling {
                    branch: &s.branch,
                    reason: self.words().fill(
                        if s.reviewed {
                            "json.sibling.reviewed"
                        } else {
                            "json.sibling.open"
                        },
                        &[&s.branch],
                    ),
                })
                .collect(),
        };
        serde_json::to_string(&wire).unwrap_or_default()
    }
}
