//! Pattern: Registry (the one list of check objects; a new check is a new file and one line here).

use super::audit::Audit;
use super::checks::{ExtendsSomething, KitRun, NoBarePrimitive, OneDecisionPlace, PatternLine};
use super::contracts::Contracts;
use super::names::CheckId;
use crate::task::Task;

/// All checks as tasks of the one run loop; `Profile::select` keeps the listed ones.
#[must_use]
pub fn all<'a>(contracts: &Contracts) -> Vec<Box<dyn Task<Audit<'a>>>> {
    vec![
        Box::new(ExtendsSomething::new(contracts.clone())),
        Box::new(KitRun::new(contracts.clone())),
        Box::new(NoBarePrimitive::new(contracts.clone())),
        Box::new(PatternLine),
        Box::new(OneDecisionPlace),
    ]
}

/// The ids data may name.
#[must_use]
pub fn ids() -> [CheckId; 5] {
    [
        ExtendsSomething::ID,
        KitRun::ID,
        NoBarePrimitive::ID,
        PatternLine::ID,
        OneDecisionPlace::ID,
    ]
}
