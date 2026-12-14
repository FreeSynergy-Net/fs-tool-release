//! Pattern: Repository of data – everything the checks might want differently (word lists, known types, German glossary) is read from data files, never typed into code.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use fs_release::english_names::Data as NamesData;
use serde::Deserialize;

pub const FORBIDDEN_FILE: &str = "okf-forbidden.toml";
pub const OLD_STOCK_FILE: &str = "okf-old-stock.tsv";
const GLOSSARY_FILE: &str = "english-names-glossary.tsv";
const ALLOW_FILE: &str = "english-names-allow.tsv";

/// How the items of a forbidden set are matched.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SetKind {
    /// Whole words, case-insensitive.
    Words,
    /// Regular expressions (the data owns the pattern).
    Regex,
    /// The German stems of the English-names check (its glossary and allow list, one list).
    Glossary,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForbiddenSet {
    pub id: String,
    pub kind: SetKind,
    #[serde(default)]
    pub items: Vec<String>,
    /// Regular expressions whose matches are cut out of the text before the set is matched (allowed phrases, allowed addresses).
    #[serde(default)]
    pub strip: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Forbidden {
    /// Page types that define the words and are therefore not scanned.
    #[serde(default)]
    pub exempt_types: Vec<String>,
    #[serde(default, rename = "set")]
    pub sets: Vec<ForbiddenSet>,
}

/// All data of one run.
pub struct Data {
    pub forbidden: Forbidden,
    pub types: BTreeSet<String>,
    pub names: NamesData,
    pub old_stock: String,
}

impl Data {
    /// # Errors
    /// A data file is missing or does not parse (the text names the file).
    pub fn load(data_dir: &Path, knowledge: &Path) -> Result<Self, String> {
        let read = |p: &Path| fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
        let forbidden: Forbidden = toml::from_str(&read(&data_dir.join(FORBIDDEN_FILE))?)
            .map_err(|e| format!("{FORBIDDEN_FILE}: {e}"))?;
        let names = NamesData::parse(
            &read(&data_dir.join(GLOSSARY_FILE))?,
            &read(&data_dir.join(ALLOW_FILE))?,
            "",
        )?;
        let types =
            known_types(&fs::read_to_string(knowledge.join("types.md")).unwrap_or_default());
        let old_stock = fs::read_to_string(data_dir.join(OLD_STOCK_FILE)).unwrap_or_default();
        Ok(Self {
            forbidden,
            types,
            names,
            old_stock,
        })
    }
}

/// The values of the `type` column of the table in `types.md` (cell 2 of each row, split at commas).
#[must_use]
pub fn known_types(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        if cells.len() < 3 || cells[1].starts_with('-') || cells[1].trim_matches('`') == "type" {
            continue;
        }
        for kind in cells[1].split(',') {
            let kind = kind.trim().trim_matches('`');
            if !kind.is_empty() {
                out.insert(kind.to_string());
            }
        }
    }
    out
}
