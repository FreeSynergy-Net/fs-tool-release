//! Pattern: Value object (parse, don't validate) – the schedule parts of a run: `start` and `due` (epoch seconds) and a
//! `budget`. They have EXACTLY the shape and the names of the Task fields of CUT-task-module.md sections 2a and 2b, so the
//! Gantt display reads ONE data kind for runs and tasks (a test compares the names with `task-field-names` of `data/runs.toml`).

use serde::{Deserialize, Serialize};

use crate::runs::{RunError, RunRules};

/// A moment in epoch seconds (the `start` and `due` of a Task, `JSCalendar` names).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Moment(i64);

impl Moment {
    #[must_use]
    pub fn from_epoch(seconds: i64) -> Moment {
        Moment(seconds)
    }

    #[must_use]
    pub fn epoch(self) -> i64 {
        self.0
    }
}

/// What a budget is counted in (`percent-weekly-limit`, `money-eur`, ...): a word of `data/runs.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DimensionWord(String);

impl DimensionWord {
    /// # Errors
    /// `err.dimension` (with the allowed words) when the profile does not list the word.
    pub fn parse(word: &str, rules: &RunRules) -> Result<DimensionWord, RunError> {
        if rules.dimensions().iter().any(|d| d == word) {
            Ok(DimensionWord(word.to_string()))
        } else {
            Err(RunError::new(
                "err.dimension",
                &[word, &rules.dimensions().join(", ")],
            ))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The budget of a run: an amount in hundredths of the unit of its OWN dimension (a budget keeps its dimension, a capacity
/// profile only proposes it). The same shape the Task kind uses (`Measure` with a `dimension`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    amount: u32,
    dimension: DimensionWord,
}

impl Budget {
    #[must_use]
    pub fn new(amount: u32, dimension: DimensionWord) -> Budget {
        Budget { amount, dimension }
    }

    #[must_use]
    pub fn amount(&self) -> u32 {
        self.amount
    }

    #[must_use]
    pub fn dimension(&self) -> &DimensionWord {
        &self.dimension
    }
}

#[cfg(test)]
mod tests {
    use super::{Budget, DimensionWord};
    use crate::runs::RunRules;

    const RULES: &str = "dir = \"d\"\nworkflows-dir = \"w\"\nkind-prefix = \"build\"\nnotes = []\nchild-kind = \"build.target\"\nbudget-dimensions = [\"money-eur\"]\ntask-field-names = []\n[what-is-it]\nobject-kinds = [\"object\"]\nmin-users = 2\nmax-users = 3\n";

    #[test]
    fn a_dimension_must_be_a_word_of_the_profile() {
        let rules = RunRules::parse(RULES).unwrap();
        let money = DimensionWord::parse("money-eur", &rules).unwrap();
        assert_eq!(Budget::new(250, money).amount(), 250);
        assert!(DimensionWord::parse("furlongs", &rules).is_err());
    }
}
