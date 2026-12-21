//! Pattern: Projection – the children of one parent run and what their facts say at a head. The parent stores no child state;
//! "complete" is read only from the NEWEST child of a target (a re-run is a new child, the old ones stay as history).

use std::collections::BTreeMap;

use crate::runs::{Head, RunId, RunRecord, Target, TargetResult, TargetSource};

/// Why a child is listed by `plan`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Why {
    /// No result at this head yet.
    NoResult,
    /// The result at this head is red.
    Red,
    /// These runs (named by id) are not green at this head.
    Waiting(Vec<RunId>),
}

/// One line of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub id: RunId,
    pub target: Target,
    pub why: Why,
}

/// The children of one parent, newest child per target first-class.
#[derive(Debug, Clone)]
pub struct Children {
    all: Vec<RunRecord>,
}

impl Children {
    /// The children of `parent` among `records`.
    #[must_use]
    pub fn of(parent: &RunId, records: &[RunRecord]) -> Children {
        let all = records
            .iter()
            .filter(|r| r.parent() == Some(parent) && r.target().is_some())
            .cloned()
            .collect();
        Children { all }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Every child, history included.
    #[must_use]
    pub fn history(&self) -> &[RunRecord] {
        &self.all
    }

    /// The newest child of each target, sorted by target.
    #[must_use]
    pub fn newest(&self) -> Vec<&RunRecord> {
        let mut by: BTreeMap<&Target, &RunRecord> = BTreeMap::new();
        for child in &self.all {
            if let Some(target) = child.target() {
                let keep = by.get(target).is_none_or(|c| c.round() < child.round());
                if keep {
                    by.insert(target, child);
                }
            }
        }
        by.into_values().collect()
    }

    #[must_use]
    pub fn newest_of(&self, target: &Target) -> Option<&RunRecord> {
        self.newest()
            .into_iter()
            .find(|c| c.target() == Some(target))
    }

    /// The round a new child of `target` gets.
    #[must_use]
    pub fn next_round(&self, target: &Target) -> u32 {
        self.newest_of(target).map_or(1, |c| c.round() + 1)
    }

    fn green_at(child: &RunRecord, head: &Head) -> bool {
        child.result_at(head).is_some_and(TargetResult::is_green)
    }

    /// True when the newest child of the target of `id` is green at exactly `head`.
    fn run_green(&self, id: &RunId, head: &Head) -> bool {
        let target = self
            .all
            .iter()
            .find(|c| c.id() == id)
            .and_then(RunRecord::target);
        target
            .and_then(|t| self.newest_of(t))
            .is_some_and(|c| Self::green_at(c, head))
    }

    /// The children that must run now (a complete child is not listed), the waiting ones named with what they wait for.
    #[must_use]
    pub fn plan(&self, head: &Head) -> Vec<Planned> {
        let mut out = Vec::new();
        for child in self.newest() {
            if Self::green_at(child, head) {
                continue;
            }
            let Some(target) = child.target() else {
                continue;
            };
            let blockers: Vec<RunId> = child
                .depends_on()
                .iter()
                .filter(|d| !self.run_green(d, head))
                .cloned()
                .collect();
            let why = if !blockers.is_empty() {
                Why::Waiting(blockers)
            } else if child.result_at(head).is_some() {
                Why::Red
            } else {
                Why::NoResult
            };
            out.push(Planned {
                id: child.id().clone(),
                target: target.clone(),
                why,
            });
        }
        out
    }

    /// (green, all) over the newest child of each target.
    #[must_use]
    pub fn green_count(&self, head: &Head) -> (usize, usize) {
        let newest = self.newest();
        let green = newest.iter().filter(|c| Self::green_at(c, head)).count();
        (green, newest.len())
    }

    /// Done by facts: every REQUIRED target among `wanted` (the targets that apply plus those with a child) has a newest
    /// child that is green at `head`. Optional targets never block.
    #[must_use]
    pub fn is_done(&self, head: &Head, wanted: &[Target], source: &dyn TargetSource) -> bool {
        let mut targets: Vec<&Target> = wanted.iter().collect();
        targets.extend(self.newest().into_iter().filter_map(RunRecord::target));
        targets
            .into_iter()
            .filter(|t| source.is_required(t))
            .all(|t| self.newest_of(t).is_some_and(|c| Self::green_at(c, head)))
    }
}
