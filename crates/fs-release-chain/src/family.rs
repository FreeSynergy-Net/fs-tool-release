//! Pattern: Specification (parts) – the OS families of a green judgement: what the head is for, and how each family stands.

use std::collections::BTreeMap;

use crate::green::{Input, Line};

/// What the green head is for. Landing and pinning wait for the first OS family only; the tag waits for every family at exactly
/// its own sha (no result of another sha, no tree-equal carry-over).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Land,
    Tag,
}

/// How one OS family stands at one sha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FamilyState {
    Green,
    Pending,
    Red,
    Missing,
}

impl FamilyState {
    /// The word of the evidence and of the data file.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Pending => "pending",
            Self::Red => "red",
            Self::Missing => "missing",
        }
    }
}

/// The state of each family from the runs that count.
pub(crate) fn family_states(
    i: &Input,
    picked: &BTreeMap<String, Line>,
) -> Vec<(String, FamilyState)> {
    i.families
        .iter()
        .map(|f| {
            let mut state = FamilyState::Green;
            for w in &f.workflows {
                let now = match picked.get(&w.to_lowercase()) {
                    None => FamilyState::Missing,
                    Some(l) if l.run.status != "completed" => FamilyState::Pending,
                    Some(l) if l.run.conclusion == "success" || l.exempt => FamilyState::Green,
                    Some(_) => FamilyState::Red,
                };
                // red outranks missing outranks pending outranks green
                let rank = |s: FamilyState| match s {
                    FamilyState::Green => 0,
                    FamilyState::Pending => 1,
                    FamilyState::Missing => 2,
                    FamilyState::Red => 3,
                };
                if rank(now) > rank(state) {
                    state = now;
                }
            }
            (f.name.clone(), state)
        })
        .collect()
}

/// Whether the workflow belongs to an OS family that landing does not wait for (every family but the first).
pub(crate) fn later_family(i: &Input, workflow: &str) -> bool {
    i.gate == Gate::Land
        && i.families
            .iter()
            .skip(1)
            .any(|f| crate::green::is(&f.workflows, workflow))
        && !i
            .families
            .first()
            .is_some_and(|f| crate::green::is(&f.workflows, workflow))
}
