//! Pattern: Projection – the state of a branch in the build workflow is computed from facts that already exist (CI runs,
//! verdict rows, tags, heads); nothing stores a second "done". Each step asks ITS predicate object "are you done on these
//! facts?", the steps and their words are data. Design: `CUT-build-workflow.md`, step BW-1.

use crate::status::facts::{Facts, Sibling};
use crate::status::phase::Phase;
use crate::status::predicates::{find, Ask};
use crate::status::state::{Percent, Reason, StepState};
use crate::status::steps::StepSpec;
use crate::status::words::Words;

/// One step with its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub id: String,
    pub title: String,
    pub actor: String,
    pub state: StepState,
    pub phase: Phase,
}

/// The projection of one branch: every step with its state, and what else the facts show.
#[derive(Debug, Clone)]
pub struct Status {
    /// The id of the run of this branch, when there is one.
    pub run: Option<String>,
    pub repo: String,
    pub branch: String,
    pub head: Option<String>,
    pub lines: Vec<Line>,
    pub siblings: Vec<Sibling>,
    words: Words,
}

impl Status {
    /// Asks every step's predicate about the facts.
    ///
    /// # Errors
    /// A sentence when a step names a predicate the program does not have.
    pub fn project(
        repo: &str,
        branch: &str,
        specs: &[StepSpec],
        facts: &Facts,
        words: &Words,
    ) -> Result<Status, String> {
        let mut lines = Vec::new();
        for spec in specs {
            let Some(predicate) = find(&spec.done_when) else {
                return Err(format!(
                    "step {} names the done-when `{}`, which the program does not have",
                    spec.id, spec.done_when
                ));
            };
            let state = predicate.judge(&Ask {
                facts,
                words,
                arg: &spec.arg,
            });
            lines.push(Line {
                id: spec.id.clone(),
                title: words.fill(&spec.title, &[]),
                actor: words.fill(&spec.actor, &[]),
                state,
                phase: spec.phase,
            });
        }
        Ok(Status {
            run: facts
                .run
                .as_ref()
                .map(|r| r.record().id().as_str().to_string()),
            repo: repo.to_string(),
            branch: branch.to_string(),
            head: facts.head.clone(),
            lines,
            siblings: facts.siblings.clone(),
            words: words.clone(),
        })
    }

    /// Done steps of the steps that can be judged; a step without a reader yet does not count against the branch.
    #[must_use]
    pub fn percent(&self) -> Percent {
        let readable = self.lines.iter().filter(|l| l.state.is_readable());
        Percent::of(
            self.lines.iter().filter(|l| l.state.is_done()).count(),
            readable.count(),
        )
    }

    /// The first step that is not done and can be judged: what the branch waits for.
    #[must_use]
    pub fn next(&self) -> Option<&Line> {
        self.lines
            .iter()
            .find(|l| l.state.is_readable() && !l.state.is_done())
    }

    /// The reason of the whole branch as one sentence, empty when everything that can be read is done.
    #[must_use]
    pub fn headline(&self) -> Reason {
        self.next().map_or_else(Reason::default, |line| {
            Reason::new(line.state.reason().text())
        })
    }

    /// The sentences of this run.
    #[must_use]
    pub fn words(&self) -> &Words {
        &self.words
    }
}
