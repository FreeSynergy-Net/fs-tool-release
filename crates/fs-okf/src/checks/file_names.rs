//! Pattern: Specification – "file names are English": ASCII only, and no word of the German glossary of the English-names check (one list for the whole repo).

use fs_release::english_names::Data as NamesData;

use crate::bundle::Bundle;
use crate::check::Check;
use crate::finding::{Finding, RuleId};

pub struct EnglishNames {
    names: NamesData,
}

impl EnglishNames {
    #[must_use]
    pub fn new(names: &NamesData) -> Self {
        Self {
            names: names.clone(),
        }
    }
}

impl Check for EnglishNames {
    fn rule(&self) -> RuleId {
        RuleId::new("english-names")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let rule = self.rule();
        let mut out = Vec::new();
        for file in &bundle.files {
            if !file.as_str().is_ascii() {
                out.push(Finding::new(
                    file,
                    &rule,
                    "file name has a non-ASCII character",
                ));
            }
            let german = self
                .names
                .glossary
                .german_tokens(file.as_str(), &self.names.allow);
            if !german.is_empty() {
                out.push(Finding::new(
                    file,
                    &rule,
                    format!("German word in the name: {}", german.join(", ")),
                ));
            }
        }
        out
    }
}
