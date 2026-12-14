//! Pattern: Specification – "a folder's `index.md` lists its pages": every sibling page and every sub-folder (through its `index.md`) is linked.

use crate::bundle::Bundle;
use crate::check::Check;
use crate::checks::links::linked_files;
use crate::finding::{Finding, PagePath, RuleId};
use crate::page::Role;

pub struct IndexLists;

impl Check for IndexLists {
    fn rule(&self) -> RuleId {
        RuleId::new("index-lists")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        let mut out = Vec::new();
        for folder in &bundle.folders {
            let prefix = if folder.as_str().is_empty() {
                String::new()
            } else {
                format!("{folder}/")
            };
            let members = members(bundle, &prefix);
            if members.is_empty() {
                continue;
            }
            let index_path = PagePath::new(format!("{prefix}index.md"));
            let Some(index) = bundle.pages.iter().find(|p| p.path == index_path) else {
                out.push(Finding::new(
                    &index_path,
                    &rule,
                    "folder has pages but no index.md",
                ));
                continue;
            };
            let linked = linked_files(bundle, &index.path, &index.body);
            for member in members {
                if !linked.contains(&member) {
                    out.push(Finding::new(
                        &index.path,
                        &rule,
                        format!("does not list `{member}`"),
                    ));
                }
            }
        }
        out
    }
}

/// What the index of the folder `prefix` must list: sibling concept pages and the `index.md` of each sub-folder that has pages.
fn members(bundle: &Bundle, prefix: &str) -> Vec<String> {
    let direct = |path: &str| {
        path.strip_prefix(prefix)
            .is_some_and(|rest| !rest.contains('/'))
    };
    let mut out: Vec<String> = bundle
        .pages
        .iter()
        .filter(|p| p.role() == Role::Concept && direct(p.path.as_str()))
        .map(|p| p.path.as_str().to_string())
        .collect();
    for folder in &bundle.folders {
        let name = folder.as_str();
        if !name.is_empty()
            && direct(name)
            && bundle
                .pages
                .iter()
                .any(|p| p.path.as_str().starts_with(&format!("{name}/")))
        {
            out.push(format!("{name}/index.md"));
        }
    }
    out
}
