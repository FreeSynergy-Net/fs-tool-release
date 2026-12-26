//! Pattern: Value object (the foundation crates, the declared composition roots and the old stock of the levels gate).

use serde::Deserialize;

/// The list as shipped with this build.
const SHIPPED: &str = include_str!("../../../../data/levels.toml");
/// Where the list lies in the checkout of this tool (for the ratchet against `origin/main`).
pub const LIST_PATH: &str = "data/levels.toml";

/// The two ways a crate breaks the levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum Kind {
    /// A direct dependency on a crate that sits more than one layer below.
    #[serde(rename = "skip-edge")]
    SkipEdge,
    /// A `pub use` of a crate of another layer.
    #[serde(rename = "re-export")]
    ReExport,
}

impl Kind {
    /// The word of the data file.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::SkipEdge => "skip-edge",
            Self::ReExport => "re-export",
        }
    }
}

/// A declared composition root: it picks the parts and hands them on, so its direct edges to lower layers are by design (reported as accepted, never a finding).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Root {
    pub repo: String,
    #[serde(rename = "crate")]
    pub name: String,
    pub owner: String,
    pub reason: String,
}

/// A finding that exists today: measured, with an owner and a card; the list only shrinks.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Stock {
    pub repo: String,
    #[serde(rename = "crate")]
    pub name: String,
    pub kind: Kind,
    /// The crate the edge goes to, or the crate whose items are re-exported.
    pub target: String,
    pub owner: String,
    pub card: String,
}

/// The data file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    /// `information`: findings are printed and the run is green; `red`: a finding outside the stock is rc 1.
    pub level: String,
    /// The foundation crates (the registry: code, time, value, command): every layer may use them directly; they are never a skip edge.
    pub foundation: Vec<String>,
    #[serde(default)]
    pub root: Vec<Root>,
    #[serde(default)]
    pub stock: Vec<Stock>,
}

impl Data {
    /// The list of this build.
    ///
    /// # Errors
    /// See [`Data::parse`].
    pub fn shipped() -> Result<Self, String> {
        Self::parse(SHIPPED)
    }

    /// Parses and checks a list text.
    ///
    /// # Errors
    /// A parse error, a level that is not `information` or `red`, an empty foundation list, a stock line or root without owner and card or reason.
    pub fn parse(text: &str) -> Result<Self, String> {
        let d: Self = toml::from_str(text).map_err(|e| format!("levels.toml: {e}"))?;
        if !["information", "red"].contains(&d.level.as_str()) {
            return Err(format!("levels.toml: unknown level {}", d.level));
        }
        if d.foundation.is_empty() {
            return Err("levels.toml: the foundation list may not be empty".into());
        }
        for s in &d.stock {
            if s.owner.trim().is_empty() || s.card.trim().is_empty() {
                return Err(format!(
                    "levels.toml: stock {} {} {}: an owner and a card are needed",
                    s.repo, s.name, s.target
                ));
            }
        }
        for r in &d.root {
            if r.owner.trim().is_empty() || r.reason.trim().is_empty() {
                return Err(format!(
                    "levels.toml: root {} {}: an owner and a reason are needed",
                    r.repo, r.name
                ));
            }
        }
        Ok(d)
    }

    /// Whether the crate is a foundation crate.
    #[must_use]
    pub fn is_foundation(&self, krate: &str) -> bool {
        self.foundation.iter().any(|f| f == krate)
    }

    /// Whether the crate is a declared composition root.
    #[must_use]
    pub fn is_root(&self, repo: &str, krate: &str) -> bool {
        self.root.iter().any(|r| r.repo == repo && r.name == krate)
    }

    /// The stock line of a finding.
    #[must_use]
    pub fn stock_of(&self, repo: &str, krate: &str, kind: Kind, target: &str) -> Option<&Stock> {
        self.stock
            .iter()
            .find(|s| s.repo == repo && s.name == krate && s.kind == kind && s.target == target)
    }
}

/// The ratchet: the gate only gets stricter. Every line says a change of `new` against `base` that loosens it: a stock entry added, a crate added to the foundation,
/// a composition root added, or the level lowered from `red` to `information`.
#[must_use]
pub fn loosened(base: &Data, new: &Data) -> Vec<String> {
    let mut rows: Vec<String> = new
        .stock
        .iter()
        .filter(|s| base.stock_of(&s.repo, &s.name, s.kind, &s.target).is_none())
        .map(|s| {
            format!(
                "{} {} {} {}: a stock entry was added (the stock only shrinks)",
                s.repo,
                s.name,
                s.kind.word(),
                s.target
            )
        })
        .collect();
    rows.extend(
        new.foundation
            .iter()
            .filter(|c| !base.is_foundation(c))
            .map(|c| {
                format!("{c}: a crate was added to the foundation (the foundation only shrinks)")
            }),
    );
    rows.extend(
        new.root
            .iter()
            .filter(|r| !base.is_root(&r.repo, &r.name))
            .map(|r| {
                format!(
                    "{} {}: a composition root was added (roots are decided by the owner, not added by a head)",
                    r.repo, r.name
                )
            }),
    );
    if base.level == "red" && new.level != "red" {
        rows.push("level: lowered from red (the level only rises)".to_string());
    }
    rows
}
