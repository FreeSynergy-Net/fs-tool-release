//! Pattern: Specification (the data files of the gate `crate-names`; no name list in code).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use fs_tool_pointer_text::{RetiredNames, RETIRED_WAVE_FILE};

pub const CONFIG_FILE: &str = "crate-names.toml";
pub use fs_tool_pointer_text::RETIRED_FILE;
pub const BASELINE_FILE: &str = "crate-names-baseline.tsv";

/// One line of the baseline: the kind of break (`keyword` or `old-use`), the repo and the name (`<crate>` or `<manifest> <old crate>`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub kind: String,
    pub repo: String,
    pub name: String,
}

/// The data: keywords a crate name starts with, exempt foreign crates, frozen repos, retired names (old to new) and the baseline text.
#[derive(Debug, Default)]
pub struct Data {
    pub keywords: Vec<String>,
    pub exempt: BTreeSet<String>,
    pub frozen: BTreeSet<String>,
    pub retired: BTreeMap<String, String>,
    pub baseline_text: String,
}

impl Data {
    /// Load the three data files of `dir`.
    ///
    /// # Errors
    /// A file is missing or malformed.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let read = |f: &str| {
            fs::read_to_string(dir.join(f)).map_err(|e| format!("{}: {e}", dir.join(f).display()))
        };
        let cfg: toml::Table = read(CONFIG_FILE)?
            .parse()
            .map_err(|e| format!("{CONFIG_FILE}: {e}"))?;
        let list = |k: &str| -> Vec<String> {
            cfg.get(k)
                .and_then(toml::Value::as_array)
                .map_or_else(Vec::new, |a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_string))
                        .collect()
                })
        };
        let mut keywords = list("keywords");
        keywords.extend(crate::program_code::Families::embedded().keywords());
        if keywords.is_empty() {
            return Err(format!("{CONFIG_FILE}: `keywords` is empty"));
        }
        let retired =
            RetiredNames::parse_with_wave(&read(RETIRED_FILE)?, &read(RETIRED_WAVE_FILE)?)?
                .into_rows();
        Ok(Self {
            keywords,
            exempt: list("exempt").into_iter().collect(),
            frozen: list("frozen").into_iter().collect(),
            retired,
            baseline_text: read(BASELINE_FILE)?,
        })
    }
}

/// The baseline lines `kind<TAB>repo<TAB>name` (comments with `#`).
///
/// # Errors
/// A line is not three columns.
pub fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = line.splitn(3, '\t').collect();
        if c.len() != 3 {
            return Err(format!(
                "{BASELINE_FILE} line {}: need `kind<TAB>repo<TAB>name`",
                n + 1
            ));
        }
        out.push(Entry {
            kind: c[0].into(),
            repo: c[1].into(),
            name: c[2].into(),
        });
    }
    Ok(out)
}

#[must_use]
pub fn render(entries: &BTreeSet<Entry>) -> String {
    let mut s = String::from(
        "# Old stock of the gate `crate-names` (fs-ci check-crate-names): breaks that existed before the gate, one `kind<TAB>repo<TAB>name` per line.\n\
         # kind `keyword` = a crate name without a keyword of data/crate-names.toml in a repo that is not a program; kind `old-use` = a manifest that\n\
         # depends on an old crate name of data/retired-crate-names.tsv (`name` = `<manifest> <old crate>`). A line may only vanish, never be added;\n\
         # written by `fs-ci check-crate-names --write-baseline`, never typed by hand.\n",
    );
    for e in entries {
        let _ = writeln!(s, "{}\t{}\t{}", e.kind, e.repo, e.name);
    }
    s
}
