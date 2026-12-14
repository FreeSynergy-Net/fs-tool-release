//! Pattern: Adapter – OKF v0.3 spec conformance (section 11) comes from the crate `okf-validator` behind OUR trait `Conformance`; our own checks sit beside it and nothing is patched inside it.

use std::path::Path;

use okf_core::Bundle as OkfBundle;
use okf_validator::{validate_bundle, Severity};

use crate::bundle::Bundle;
use crate::check::Check;
use crate::finding::{Finding, PagePath, RuleId};

pub const RULE: &str = "spec-conformance";

/// A judge of the OKF spec: what in the folder breaks the spec (a violation only, never a hint).
pub trait Conformance {
    /// One `(page, reason)` per violation; a page is `None` when the violation is of the whole bundle.
    fn violations(&self, root: &Path) -> Vec<(Option<PagePath>, String)>;
}

/// The adapter for the foreign crate `okf-validator` (pinned `=0.3.0`, default features off).
pub struct OkfValidator;

impl Conformance for OkfValidator {
    fn violations(&self, root: &Path) -> Vec<(Option<PagePath>, String)> {
        let bundle = match OkfBundle::load(root) {
            Ok(b) => b,
            Err(e) => return vec![(None, format!("bundle cannot be loaded: {e}"))],
        };
        validate_bundle(&bundle)
            .diagnostics
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| {
                let page = d
                    .path
                    .as_deref()
                    .map(|p| PagePath::new(p.strip_prefix(root).unwrap_or(p).to_string_lossy()));
                (page, d.message)
            })
            .collect()
    }
}

/// The check that runs a `Conformance` judge.
pub struct SpecCheck {
    judge: Box<dyn Conformance>,
}

impl SpecCheck {
    #[must_use]
    pub fn new(judge: Box<dyn Conformance>) -> Self {
        Self { judge }
    }
}

impl Check for SpecCheck {
    fn rule(&self) -> RuleId {
        RuleId::new(RULE)
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        self.judge
            .violations(&bundle.root)
            .into_iter()
            .map(|(page, reason)| {
                Finding::new(&page.unwrap_or_else(|| PagePath::new(".")), &rule, reason)
            })
            .collect()
    }
}
