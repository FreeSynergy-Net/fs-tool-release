//! Pattern: Specification – "a Rule or Decision page names where it comes from": a non-empty `sources` list.

use yaml_serde::Value;

use crate::bundle::Bundle;
use crate::check::Check;
use crate::finding::{Finding, RuleId};

/// The page types that must carry `sources`.
const NEED_SOURCES: [&str; 2] = ["Rule", "Decision"];

pub struct SourcesPresent;

impl Check for SourcesPresent {
    fn rule(&self) -> RuleId {
        RuleId::new("sources")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        bundle
            .pages
            .iter()
            .filter(|p| p.kind().is_some_and(|k| NEED_SOURCES.contains(&k)))
            .filter(|p| !has_sources(p.front.get("sources")))
            .map(|p| {
                Finding::new(
                    &p.path,
                    &rule,
                    format!(
                        "a {} page needs a non-empty `sources` list",
                        p.kind().unwrap_or("")
                    ),
                )
            })
            .collect()
    }
}

/// Spec section 11.2: null, empty string and empty list are the same as absent; one item counts as a list.
fn has_sources(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Sequence(items)) => !items.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
