//! Pattern: Specification – "a local link points at a file of the bundle": links are read from the Markdown event stream (pulldown-cmark), resolved by us (spec section 6), external links are never fetched.

use std::collections::BTreeSet;

use pulldown_cmark::{Event, Options, Parser, Tag};

use crate::bundle::Bundle;
use crate::check::Check;
use crate::finding::{Finding, PagePath, RuleId};

/// The local link targets of a body (images and links), fragments and queries cut off.
#[must_use]
pub fn local_targets(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for event in Parser::new_ext(body, Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES) {
        let Event::Start(Tag::Link { dest_url: dest, .. } | Tag::Image { dest_url: dest, .. }) =
            event
        else {
            continue;
        };
        let target = dest.split(['#', '?']).next().unwrap_or("");
        if target.is_empty() || is_external(target) {
            continue;
        }
        out.push(target.to_string());
    }
    out
}

/// A scheme (`https:`, `mailto:`) before any `/`, or a protocol-relative `//`.
fn is_external(target: &str) -> bool {
    target.starts_with("//")
        || target
            .split('/')
            .next()
            .is_some_and(|first| first.contains(':'))
}

/// Resolve a target from the page's folder (or from the root with a leading `/`); `None` when it leaves the bundle.
#[must_use]
pub fn resolve(from: &PagePath, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = if target.starts_with('/') || from.folder().is_empty() {
        Vec::new()
    } else {
        from.folder().split('/').collect()
    };
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// The pages a page links to that exist in the bundle, as bundle paths.
#[must_use]
pub fn linked_files(bundle: &Bundle, from: &PagePath, body: &str) -> BTreeSet<String> {
    local_targets(body)
        .iter()
        .filter_map(|t| resolve(from, t))
        .filter(|p| bundle.has_file(p) || bundle.has_folder(p))
        .collect()
}

pub struct LinksResolve;

impl Check for LinksResolve {
    fn rule(&self) -> RuleId {
        RuleId::new("links")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        let mut out = Vec::new();
        for page in &bundle.pages {
            for target in local_targets(&page.body) {
                match resolve(&page.path, &target) {
                    None => out.push(Finding::new(
                        &page.path,
                        &rule,
                        format!("`{target}` leaves the bundle"),
                    )),
                    Some(p) if bundle.has_file(&p) || bundle.has_folder(&p) => {}
                    Some(_) => out.push(Finding::new(
                        &page.path,
                        &rule,
                        format!("`{target}` does not exist"),
                    )),
                }
            }
        }
        out
    }
}
