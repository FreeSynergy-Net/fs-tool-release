//! Pattern: Specification (the closed list of family words of repo names, and the ratchet over it: a new word needs the reference of the advisors' decision and keeps the floors).

use serde::Deserialize;

use super::legacy::List;

/// The list shipped with this revision of fs-release (never taken from the caller).
pub const EMBEDDED: &str = include_str!("../../../../data/name-families.toml");

/// One family word, as the repo names carry it after `fs-` (`format-` for `fs-format-odf`).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Family {
    pub word: String,
    #[serde(default)]
    pub cut: String,
    #[serde(default)]
    pub row: String,
}

/// One bare code repo name, as the repo carries it after `fs-` (`compositor` for the repo `fs-compositor`): a repo that is no program although its name has no family word.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct Bare {
    pub name: String,
    #[serde(default)]
    pub cut: String,
    #[serde(default)]
    pub row: String,
}

/// The whole list file.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Families {
    #[serde(default)]
    pub family: Vec<Family>,
    #[serde(default)]
    pub bare: Vec<Bare>,
}

impl Families {
    /// Parses a list text.
    ///
    /// # Errors
    /// The text is not valid TOML of the list.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The embedded list.
    ///
    /// # Panics
    /// Never in a built tool: the text is checked by the tests.
    #[must_use]
    pub fn embedded() -> Self {
        Self::parse(EMBEDDED).unwrap_or_default()
    }

    /// The words, as the `prefixes` of the program-code list carry them.
    #[must_use]
    pub fn words(&self) -> Vec<String> {
        self.family.iter().map(|f| f.word.clone()).collect()
    }

    /// The bare code repo names, as the `names` of the program-code list carry them.
    #[must_use]
    pub fn bare_names(&self) -> Vec<String> {
        self.bare.iter().map(|b| b.name.clone()).collect()
    }

    /// The words as crate-name keywords (`fs-format-`).
    #[must_use]
    pub fn keywords(&self) -> Vec<String> {
        self.family
            .iter()
            .map(|f| format!("fs-{}", f.word))
            .collect()
    }
}

pub use fs_tool_sys::advisors::names_two_advisors;

/// The floors no entry may weaken, whatever its row says.
#[must_use]
pub fn floors(f: &Family, old_stock: &List) -> Vec<String> {
    let mut out = Vec::new();
    let w = f.word.as_str();
    if w.is_empty() || w == "-" {
        out.push(format!("{w:?}: a family word must not be empty"));
    }
    if !w.ends_with('-') {
        out.push(format!("{w}: a family word ends with \"-\""));
    }
    if w.starts_with("fs-") {
        out.push(format!(
            "{w}: a family word is written without \"fs-\" (a bare `fs-` would exempt every repo)"
        ));
    }
    let program = |r: &str| {
        let n = r.rsplit('/').next().unwrap_or(r);
        n.strip_prefix("fs-").is_some_and(|x| x.starts_with(w))
    };
    if !w.is_empty() && old_stock.legacy.iter().any(|l| program(&l.repo)) {
        out.push(format!(
            "{w}: it is a prefix of a program repo of the old stock"
        ));
    }
    out
}

/// The floors no bare name may weaken: not empty, written without `fs-`, lower case letters and digits only (one word), and no program repo of the old stock.
#[must_use]
pub fn bare_floors(b: &Bare, old_stock: &List) -> Vec<String> {
    let mut out = Vec::new();
    let n = b.name.as_str();
    if n.is_empty()
        || !n
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    {
        out.push(format!("{n:?}: a bare name is one word of lower case letters and digits, written without \"fs-\""));
    }
    let program = |r: &str| r.rsplit('/').next().unwrap_or(r) == format!("fs-{n}");
    if !n.is_empty() && old_stock.legacy.iter().any(|l| program(&l.repo)) {
        out.push(format!("{n}: it is a program repo of the old stock"));
    }
    out
}

/// The ratchet: every new word needs a cut, a row naming two advisors, and the floors. A word may disappear, never appear silently.
#[must_use]
pub fn ratchet(base: &Families, new: &Families, old_stock: &List) -> Vec<String> {
    let mut out = Vec::new();
    for f in &new.family {
        out.extend(floors(f, old_stock));
        if base.family.contains(f) {
            continue;
        }
        if f.cut.trim().is_empty() {
            out.push(format!(
                "{}: new or changed family word without `cut` (the deciding cut)",
                f.word
            ));
        }
        if !names_two_advisors(&f.row) {
            out.push(format!("{}: new or changed family word without `row` naming two advisors (Advisor<N>+Advisor<M> ...)", f.word));
        }
    }
    for b in &new.bare {
        out.extend(bare_floors(b, old_stock));
        if base.bare.contains(b) {
            continue;
        }
        if b.cut.trim().is_empty() {
            out.push(format!(
                "{}: new or changed bare name without `cut` (the deciding cut)",
                b.name
            ));
        }
        if !names_two_advisors(&b.row) {
            out.push(format!("{}: new or changed bare name without `row` naming two advisors (Advisor<N>+Advisor<M> ...)", b.name));
        }
    }
    out
}
