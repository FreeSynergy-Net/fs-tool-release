//! Pattern: Registry (the one list of check objects; a new check is a new file and one line here).

use crate::check::Check;
use crate::checks::{
    DataOnlyCrate, DataSourceWords, DecisionShape, ExtendsSomething, FrozenDependency,
    GeneratedFile, HandRecordHandler, KindInHost, KitRun, NoBarePrimitive, OneDecisionPlace,
    PatternLine, PointerCrate, SealedConstructor,
};
use crate::contracts::Contracts;
use crate::names::CheckId;

/// All checks.
#[must_use]
pub fn all(contracts: &Contracts) -> Vec<Box<dyn Check>> {
    vec![
        Box::new(ExtendsSomething::new(contracts.clone())),
        Box::new(KitRun::new(contracts.clone())),
        Box::new(NoBarePrimitive::new(contracts.clone())),
        Box::new(PatternLine),
        Box::new(OneDecisionPlace),
        Box::new(DecisionShape),
        Box::new(HandRecordHandler),
        Box::new(KindInHost),
        Box::new(PointerCrate),
        Box::new(DataSourceWords),
        Box::new(DataOnlyCrate),
        Box::new(GeneratedFile),
        Box::new(SealedConstructor::embedded()),
        Box::new(FrozenDependency),
    ]
}

/// The ids data may name, taken from the list itself.
#[must_use]
pub fn ids(checks: &[Box<dyn Check>]) -> Vec<CheckId> {
    checks.iter().map(Check::id).collect()
}
