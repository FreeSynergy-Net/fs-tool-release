//! Pattern: Specification – "a page is a well-formed concept": its frontmatter parses (unique keys), it has a `type`, and the type is on the list of `types.md` (read as data).

use std::collections::BTreeSet;

use crate::bundle::Bundle;
use crate::check::Check;
use crate::finding::{Finding, RuleId};
use crate::frontmatter::Front;
use crate::page::Role;

/// The frontmatter of every page parses as a mapping with unique keys.
pub struct FrontmatterValid;

impl Check for FrontmatterValid {
    fn rule(&self) -> RuleId {
        RuleId::new("frontmatter")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        bundle
            .pages
            .iter()
            .filter_map(|p| match &p.front {
                Front::Broken(why) => Some(Finding::new(&p.path, &rule, why.clone())),
                _ => None,
            })
            .collect()
    }
}

/// Every concept page has a `type`.
pub struct TypePresent;

impl Check for TypePresent {
    fn rule(&self) -> RuleId {
        RuleId::new("type-present")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        bundle
            .pages
            .iter()
            .filter(|p| {
                p.role() == Role::Concept
                    && !matches!(p.front, Front::Broken(_))
                    && p.kind().is_none()
            })
            .map(|p| Finding::new(&p.path, &rule, "page has no `type` in its frontmatter"))
            .collect()
    }
}

/// The `type` of every concept page is on the list of `types.md`.
pub struct TypeKnown {
    known: BTreeSet<String>,
}

impl TypeKnown {
    #[must_use]
    pub fn new(known: BTreeSet<String>) -> Self {
        Self { known }
    }
}

impl Check for TypeKnown {
    fn rule(&self) -> RuleId {
        RuleId::new("type-known")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        bundle
            .pages
            .iter()
            .filter(|p| p.role() == Role::Concept)
            .filter_map(|p| {
                let kind = p.kind()?;
                (!self.known.contains(kind)).then(|| {
                    Finding::new(
                        &p.path,
                        &rule,
                        format!("type `{kind}` is not on the list in types.md"),
                    )
                })
            })
            .collect()
    }
}
