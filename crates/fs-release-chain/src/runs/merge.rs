//! Pattern: Projection – ONE error list for all targets: one entry per distinct (crate, file, line, message), naming EVERY
//! target it occurs on, sorted by crate, file, line, message (CUT-build-workflow.md section 2b point 2).

use std::collections::{BTreeMap, BTreeSet};

use crate::runs::{ErrorEntry, Target};

/// One merged entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub entry: ErrorEntry,
    /// Sorted, without repeats.
    pub targets: Vec<Target>,
}

/// Merges the errors of every target.
#[must_use]
pub fn merge(per_target: &[(Target, Vec<ErrorEntry>)]) -> Vec<Merged> {
    let mut by: BTreeMap<&ErrorEntry, BTreeSet<&Target>> = BTreeMap::new();
    for (target, list) in per_target {
        for entry in list {
            by.entry(entry).or_default().insert(target);
        }
    }
    by.into_iter()
        .map(|(entry, targets)| Merged {
            entry: entry.clone(),
            targets: targets.into_iter().cloned().collect(),
        })
        .collect()
}

/// How many distinct targets the merged list names.
#[must_use]
pub fn target_count(list: &[Merged]) -> usize {
    list.iter()
        .flat_map(|m| m.targets.iter())
        .collect::<BTreeSet<_>>()
        .len()
}
