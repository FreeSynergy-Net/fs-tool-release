//! Pattern: Specification – "the bundle is public text": role, session and model words, internal paths and German words (all from ONE data file) appear on no page except the pages of an exempt type (the Role pages define those words).

use std::collections::BTreeSet;

use fs_release::english_names::{tokens, Data as NamesData};
use regex::Regex;

use crate::bundle::Bundle;
use crate::check::Check;
use crate::data::{Forbidden, SetKind};
use crate::finding::{Finding, RuleId};

enum Matcher {
    Pattern(Regex),
    German(NamesData),
}

struct Set {
    rule: RuleId,
    strip: Vec<Regex>,
    matcher: Matcher,
}

pub struct PublicText {
    exempt: Vec<String>,
    sets: Vec<Set>,
}

impl PublicText {
    /// # Errors
    /// A pattern of the data is not a valid regular expression.
    pub fn new(forbidden: &Forbidden, names: &NamesData) -> Result<Self, String> {
        let mut sets = Vec::new();
        for s in &forbidden.sets {
            let strip = s
                .strip
                .iter()
                .map(|p| compile(&s.id, p))
                .collect::<Result<Vec<_>, _>>()?;
            let matcher = match s.kind {
                SetKind::Glossary => Matcher::German(names.clone()),
                SetKind::Words => {
                    let alt: Vec<String> = s.items.iter().map(|w| regex::escape(w)).collect();
                    Matcher::Pattern(compile(&s.id, &format!(r"(?i)\b(?:{})\b", alt.join("|")))?)
                }
                SetKind::Regex => {
                    Matcher::Pattern(compile(&s.id, &format!("(?i)(?:{})", s.items.join("|")))?)
                }
            };
            sets.push(Set {
                rule: RuleId::new(format!("public-text-{}", s.id)),
                strip,
                matcher,
            });
        }
        Ok(Self {
            exempt: forbidden.exempt_types.clone(),
            sets,
        })
    }
}

fn compile(id: &str, pattern: &str) -> Result<Regex, String> {
    Regex::new(pattern).map_err(|e| format!("set `{id}`: pattern does not compile: {e}"))
}

impl Set {
    /// The distinct hits of this set in `text`, sorted.
    fn hits(&self, text: &str) -> BTreeSet<String> {
        let mut text = text.to_string();
        for cut in &self.strip {
            text = cut.replace_all(&text, " ").into_owned();
        }
        match &self.matcher {
            Matcher::Pattern(re) => re
                .find_iter(&text)
                .map(|m| m.as_str().to_lowercase())
                .collect(),
            Matcher::German(names) => tokens(&text)
                .into_iter()
                .filter(|t| names.glossary.contains(t) && !names.allow.permits(t))
                .collect(),
        }
    }
}

impl Check for PublicText {
    fn rule(&self) -> RuleId {
        RuleId::new("public-text")
    }

    fn run(&self, bundle: &Bundle) -> Vec<Finding> {
        let mut out = Vec::new();
        for page in &bundle.pages {
            if page
                .kind()
                .is_some_and(|k| self.exempt.iter().any(|e| e == k))
            {
                continue;
            }
            for set in &self.sets {
                let hits = set.hits(&page.text);
                if !hits.is_empty() {
                    let list: Vec<String> = hits.into_iter().collect();
                    out.push(Finding::new(&page.path, &set.rule, list.join(", ")));
                }
            }
        }
        out
    }
}
