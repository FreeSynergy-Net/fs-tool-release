//! Pattern: Specification – `Glossary::german_tokens` is the predicate "this name carries a German word", the allow list takes English look-alikes out of it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Split a name into lower-case tokens: on every character that is not a letter or digit and on camelCase borders.
#[must_use]
pub fn tokens(name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            flush(&mut cur, &mut out);
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower {
            flush(&mut cur, &mut out);
        }
        prev_lower = c.is_lowercase() || c.is_ascii_digit();
        cur.extend(c.to_lowercase());
    }
    flush(&mut cur, &mut out);
    out
}

fn flush(cur: &mut String, out: &mut Vec<String>) {
    if !cur.is_empty() {
        out.push(std::mem::take(cur));
    }
}

/// German stems and their English word (data file `english-names-glossary.tsv`: `stem<TAB>english`).
#[derive(Debug, Clone, Default)]
pub struct Glossary {
    stems: BTreeMap<String, String>,
}

impl Glossary {
    /// # Errors
    /// A line without a tab, or an empty stem or English word.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut stems = BTreeMap::new();
        for (i, line) in data_lines(text) {
            let (stem, english) = split2(line)
                .ok_or_else(|| format!("glossary line {i}: need `stem<TAB>english`"))?;
            stems.insert(stem.to_lowercase(), english.to_string());
        }
        Ok(Self { stems })
    }

    #[must_use]
    pub fn contains(&self, stem: &str) -> bool {
        self.stems.contains_key(stem)
    }

    /// The tokens of `name` that are German (a glossary stem) and not allowed.
    #[must_use]
    pub fn german_tokens(&self, name: &str, allow: &Allow) -> Vec<String> {
        tokens(name)
            .into_iter()
            .filter(|t| self.stems.contains_key(t) && !allow.permits(t))
            .collect()
    }
}

/// English words that equal a German stem: not counted (data file `english-names-allow.tsv`: `token<TAB>reason`).
#[derive(Debug, Clone, Default)]
pub struct Allow {
    tokens: BTreeSet<String>,
}

impl Allow {
    /// # Errors
    /// A line without a reason, or an entry that is no stem of the glossary (a stale entry).
    pub fn parse(text: &str, glossary: &Glossary) -> Result<Self, String> {
        let mut tokens = BTreeSet::new();
        for (i, line) in data_lines(text) {
            let (token, reason) =
                split2(line).ok_or_else(|| format!("allow line {i}: need `token<TAB>reason`"))?;
            if !glossary.contains(token) {
                return Err(format!(
                    "allow line {i}: `{token}` is no stem of the glossary, remove the entry"
                ));
            }
            let _ = reason;
            tokens.insert(token.to_string());
        }
        Ok(Self { tokens })
    }

    #[must_use]
    pub fn permits(&self, token: &str) -> bool {
        self.tokens.contains(token)
    }
}

/// The three data files of the gate.
#[derive(Debug, Clone)]
pub struct Data {
    pub glossary: Glossary,
    pub allow: Allow,
    pub baseline_text: String,
}

impl Data {
    /// # Errors
    /// Any of the texts does not parse.
    pub fn parse(glossary: &str, allow: &str, baseline: &str) -> Result<Self, String> {
        let glossary = Glossary::parse(glossary)?;
        let allow = Allow::parse(allow, &glossary)?;
        Ok(Self {
            glossary,
            allow,
            baseline_text: baseline.to_string(),
        })
    }

    /// # Errors
    /// A file is missing or does not parse.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |n: &str| {
            fs::read_to_string(dir.join(n)).map_err(|e| format!("{}: {e}", dir.join(n).display()))
        };
        Self::parse(
            &read(GLOSSARY_FILE)?,
            &read(ALLOW_FILE)?,
            &fs::read_to_string(dir.join(BASELINE_FILE)).unwrap_or_default(),
        )
    }
}

pub const GLOSSARY_FILE: &str = "english-names-glossary.tsv";
pub const ALLOW_FILE: &str = "english-names-allow.tsv";
pub const BASELINE_FILE: &str = "english-names-baseline.tsv";

/// Non-empty, non-comment lines with their 1-based number.
pub(crate) fn data_lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim_end()))
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
}

pub(crate) fn split2(line: &str) -> Option<(&str, &str)> {
    let (a, b) = line.split_once('\t')?;
    (!a.trim().is_empty() && !b.trim().is_empty()).then_some((a.trim(), b.trim()))
}
