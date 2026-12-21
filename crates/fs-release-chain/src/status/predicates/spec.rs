//! Pattern: Specification in a Registry – "are you done on these facts?" is one object per kind of fact; the data file of
//! the steps names the object of each step. A new kind of step is a new object here, nothing else changes.

use super::{
    BranchHead, CatalogTag, CiGreen, Landed, NoFactSource, ReviewRow, RunExtend, RunNote,
    TaggedReleased, TargetsGreen,
};
use crate::status::facts::Facts;
use crate::status::state::StepState;
use crate::status::words::Words;

/// What a predicate may look at: the facts, the sentences of the run and the argument its step carries in the data.
pub struct Ask<'a> {
    pub facts: &'a Facts,
    pub words: &'a Words,
    pub arg: &'a str,
}

/// One kind of "done when".
pub trait DoneWhen {
    /// The name the steps file uses.
    fn name(&self) -> &'static str;

    /// The state of the step on the facts.
    fn judge(&self, ask: &Ask) -> StepState;
}

/// Every predicate the program has.
#[must_use]
pub fn every() -> Vec<Box<dyn DoneWhen>> {
    vec![
        Box::new(BranchHead),
        Box::new(NoFactSource),
        Box::new(RunNote),
        Box::new(RunExtend),
        Box::new(TargetsGreen),
        Box::new(CiGreen),
        Box::new(ReviewRow),
        Box::new(Landed),
        Box::new(TaggedReleased),
        Box::new(CatalogTag),
    ]
}

/// One predicate by name.
#[must_use]
pub fn find(name: &str) -> Option<Box<dyn DoneWhen>> {
    every().into_iter().find(|p| p.name() == name)
}
