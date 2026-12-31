//! Pattern: Value Object (the bridge list `data/run-gates-bridges.toml`: the places where `run-gates` still runs an old script; counted, it only shrinks).

use serde::Deserialize;

/// The list as it is compiled into the binary.
pub const EMBEDDED: &str = include_str!("../../../../data/run-gates-bridges.toml");

/// The bridges the run itself uses outside the step plan (facts before the steps, report blocks after them).
pub const FACT_AND_REPORT_BRIDGES: [&str; 6] = [
    "lock-mode",
    "affected-crates",
    "profile-defined",
    "guard-snapshot",
    "evidence",
    "audit-block",
];

/// One bridge.
#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    pub id: String,
    /// `step`, `fact` or `report`.
    pub role: String,
    /// `script`, `python` or `function`.
    pub runs: String,
    pub target: String,
}

/// The whole file.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Bridges {
    pub count: usize,
    #[serde(rename = "bridge")]
    pub list: Vec<Bridge>,
}

impl Bridges {
    /// Parses and checks the list: `count` equals the number of entries, an id stands once, role and runs are known words.
    ///
    /// # Errors
    /// The text of the first thing that is wrong.
    pub fn parse(text: &str) -> Result<Bridges, String> {
        let bridges: Bridges =
            toml::from_str(text).map_err(|e| format!("run-gates-bridges.toml: {e}"))?;
        if bridges.count != bridges.list.len() {
            return Err(format!(
                "run-gates-bridges.toml: count = {} but {} entries",
                bridges.count,
                bridges.list.len()
            ));
        }
        for (i, b) in bridges.list.iter().enumerate() {
            if bridges.list[..i].iter().any(|o| o.id == b.id) {
                return Err(format!("run-gates-bridges.toml: {} stands twice", b.id));
            }
            if !["step", "fact", "report"].contains(&b.role.as_str()) {
                return Err(format!("run-gates-bridges.toml: {}: role {}", b.id, b.role));
            }
            if !["script", "python", "function"].contains(&b.runs.as_str()) {
                return Err(format!("run-gates-bridges.toml: {}: runs {}", b.id, b.runs));
            }
        }
        Ok(bridges)
    }

    /// The embedded list.
    ///
    /// # Errors
    /// When the embedded file is broken (a test keeps it whole).
    pub fn embedded() -> Result<Bridges, String> {
        Bridges::parse(EMBEDDED)
    }

    /// True when the id is listed.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.list.iter().any(|b| b.id == id)
    }
}
