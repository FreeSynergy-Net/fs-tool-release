//! Pattern: Specification (reading `data/retired-names-wave.toml`: the old crate names of the wave, counted to zero WITHOUT a pointer crate;
//! `RetiredNames::parse_with_wave` is the ONE loader that reads this file and `retired-crate-names.tsv` together).
//! Rule: an `open` row is listed (its old name may not appear as a NEW name in either list; the loader checks only that) but is not yet due: no gate counts it or turns a user of it red. A gate that refuses a [package] of a retired name outside its owner repo is a CHECKLIST card, not built.

use std::collections::{BTreeMap, BTreeSet};

use crate::retired::RetiredNames;

/// The file name inside the tool's `data/` folder.
pub const RETIRED_WAVE_FILE: &str = "retired-names-wave.toml";

/// One old name of the wave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaveRow {
    /// The old crate name.
    pub old: String,
    /// One or more new crate names (a split is one old -> several new).
    pub new: Vec<String>,
    /// The owner repo of the old name.
    pub repo: String,
    /// Is the old name in the registry index?
    pub published: bool,
    /// `<repo>@<version>` (the release that drops the old name) or `open` (listed, not yet due).
    pub drop_release: String,
}

const KEYS: [&str; 5] = ["old", "new", "repo", "published", "drop_release"];

/// Parse the file text.
///
/// # Errors
/// Not TOML, a row that is not a table, an unknown or missing key (there is NO pointer field), an empty name, a wrong
/// `drop_release` shape, or an old name twice.
pub fn parse_wave(text: &str) -> Result<Vec<WaveRow>, String> {
    let doc: toml::Table = text
        .parse()
        .map_err(|e| format!("{RETIRED_WAVE_FILE}: {e}"))?;
    let Some(rows) = doc.get("retired") else {
        return Ok(Vec::new());
    };
    let rows = rows
        .as_array()
        .ok_or_else(|| format!("{RETIRED_WAVE_FILE}: `retired` must be an array of tables"))?;
    let mut out: Vec<WaveRow> = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        let at = format!("{RETIRED_WAVE_FILE} row {}", n + 1);
        let t = row.as_table().ok_or_else(|| format!("{at}: not a table"))?;
        if let Some(k) = t.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(format!(
                "{at}: unknown key `{k}` (keys: {})",
                KEYS.join(", ")
            ));
        }
        let text_of = |k: &str| -> Result<String, String> {
            let v = t
                .get(k)
                .and_then(toml::Value::as_str)
                .ok_or_else(|| format!("{at}: `{k}` must be a text"))?;
            if v.trim().is_empty() || v != v.trim() {
                return Err(format!("{at}: `{k}` is empty or has spaces around it"));
            }
            Ok(v.to_string())
        };
        let new: Vec<String> = t
            .get("new")
            .and_then(toml::Value::as_array)
            .ok_or_else(|| format!("{at}: `new` must be a list of crate names"))?
            .iter()
            .map(|v| v.as_str().map(str::to_string))
            .collect::<Option<_>>()
            .ok_or_else(|| format!("{at}: `new` holds a non-text"))?;
        if new.is_empty() || new.iter().any(|v| v.trim().is_empty()) {
            return Err(format!("{at}: `new` is empty or holds an empty name"));
        }
        let published = t
            .get("published")
            .and_then(toml::Value::as_bool)
            .ok_or_else(|| format!("{at}: `published` must be true or false"))?;
        let drop_release = text_of("drop_release")?;
        let ok = drop_release == "open"
            || drop_release
                .split_once('@')
                .is_some_and(|(r, v)| !r.is_empty() && !v.is_empty() && !v.contains('@'));
        if !ok {
            return Err(format!(
                "{at}: `drop_release` must be `open` or `<repo>@<version>`, got `{drop_release}`"
            ));
        }
        let old = text_of("old")?;
        if out.iter().any(|r| r.old == old) {
            return Err(format!("{at}: old name `{old}` is listed twice"));
        }
        out.push(WaveRow {
            old,
            new,
            repo: text_of("repo")?,
            published,
            drop_release,
        });
    }
    Ok(out)
}

impl RetiredNames {
    /// The ONE loader of both files: the generated `retired-crate-names.tsv` and `retired-names-wave.toml`. An old name that is in
    /// both files, or a new name that is some row's old name (open rows included), is an error (an old name may not appear as a new name in either list; nothing else is checked here). The
    /// rows of the list (`contains`, `into_rows`) are the DUE ones: the tsv rows and the wave rows with a drop release; the wave rows
    /// with `open` are in `open_names()` only. A split (one old name, several new) lists its new names joined with ` + `, so a test that compares
    /// a pointer's target with the new name never matches a split (a split has no pointer).
    ///
    /// # Errors
    /// Either file does not parse, or one of the two collisions above.
    pub fn parse_with_wave(tsv: &str, wave: &str) -> Result<Self, String> {
        let mut rows = Self::parse(tsv)?.into_rows();
        let wave = parse_wave(wave)?;
        let mut old: BTreeSet<&str> = rows.keys().map(String::as_str).collect();
        for r in &wave {
            if !old.insert(&r.old) {
                return Err(format!(
                    "old name `{}` is in {RETIRED_WAVE_FILE} and in retired-crate-names.tsv",
                    r.old
                ));
            }
        }
        let new_of_tsv: Vec<&str> = rows.values().map(String::as_str).collect();
        for n in wave
            .iter()
            .flat_map(|r| r.new.iter())
            .map(String::as_str)
            .chain(new_of_tsv)
        {
            if old.contains(n) {
                return Err(format!(
                    "`{n}` is a new name and also an old (retired) name: a retired name is never reused"
                ));
            }
        }
        // the collision checks above used ALL rows; from here on only a row with a drop release is DUE (an `open` row is only listed: its old
        // name may not be a new name, but a repo that still uses it is no finding until the row names a release)
        let mut merged: BTreeMap<String, String> = std::mem::take(&mut rows);
        let mut open: BTreeSet<String> = BTreeSet::new();
        for r in wave {
            if r.drop_release == "open" {
                open.insert(r.old);
            } else {
                merged.insert(r.old, r.new.join(" + "));
            }
        }
        Ok(Self::from_rows(merged, open))
    }
}
