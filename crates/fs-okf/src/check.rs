//! Pattern: Strategy – every rule of the bundle check is one object behind `Check`; a new rule is a new file and one line in `checks::all`.

use crate::bundle::Bundle;
use crate::finding::{Finding, RuleId};

/// One rule: it reads the bundle and says what breaks it (an empty list = fine).
pub trait Check {
    /// The rule name(s) this check reports under (the first is the main one).
    fn rule(&self) -> RuleId;

    fn run(&self, bundle: &Bundle) -> Vec<Finding>;
}
