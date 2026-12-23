//! Pattern: Specification (the count per old name: what a deletion request reads to see that ONE pointer folder has no use left).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::mentions::Mention;
use super::scan::{Hit, HitKind};

/// Per old name: consumers, pointer folders, mention lines in code or config and mention lines in docs over all repos.
#[derive(Debug, Default)]
pub struct Tally(BTreeMap<String, [usize; 4]>);

impl Tally {
    /// Adds the findings of one repo.
    pub fn add(&mut self, hits: &[Hit], mentions: &[Mention]) {
        for hit in hits {
            let slot = usize::from(hit.kind == HitKind::PointerFolder);
            self.0.entry(hit.name.clone()).or_default()[slot] += 1;
        }
        for mention in mentions {
            self.0.entry(mention.name.clone()).or_default()[2 + usize::from(mention.is_doc())] += 1;
        }
    }

    /// One line per name that still has a use, sorted by name.
    pub fn print(&self) {
        for (name, [consumers, folders, code, docs]) in &self.0 {
            println!("  name {name}: consumers {consumers}, pointer folders {folders}, mentions in code/config {code}, in docs {docs}");
        }
    }
}

/// The doc mentions per repo and old name: the list the tool-made wave commits clean (`repo<TAB>name<TAB>count`, sorted).
#[derive(Debug, Default)]
pub struct DocList(BTreeMap<(String, String), usize>);

impl DocList {
    /// Adds the doc mentions of one repo.
    pub fn add(&mut self, repo: &str, mentions: &[Mention]) {
        for mention in mentions.iter().filter(|m| m.is_doc()) {
            *self
                .0
                .entry((repo.to_string(), mention.name.clone()))
                .or_default() += 1;
        }
    }

    /// The text of the list file.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::from("# doc mentions of retired names: repo<TAB>name<TAB>count (fs-ci retired-count --doc-list)\n");
        for ((repo, name), count) in &self.0 {
            let _ = writeln!(out, "{repo}\t{name}\t{count}");
        }
        out
    }
}
