//! Pattern: Specification (the list of targets with runner and steps is DATA, `data/platform-targets.toml`; the workflow matrix and the steps of a run are read from it, no target is named in a branch of code).

use serde::Deserialize;

/// The list shipped with this revision of fs-release (never taken from the caller).
pub const EMBEDDED: &str = include_str!("../../../../data/platform-targets.toml");
/// The cargo subcommands a step may be (a closed set of what the table can read).
const STEPS: &[&str] = &["check", "clippy", "test"];

/// One target: what to install, where to run, what to run.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: String,
    pub runner: String,
    pub steps: Vec<String>,
}

/// The whole file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetList {
    pub target: Vec<Target>,
}

impl TargetList {
    /// Parses and checks a list text.
    ///
    /// # Errors
    /// Not valid TOML of the list, a duplicate name, no steps, or a step that is not `check`, `clippy` or `test`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let list: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for (i, t) in list.target.iter().enumerate() {
            if list.target[..i].iter().any(|o| o.name == t.name) {
                return Err(format!("{}: listed twice", t.name));
            }
            if t.steps.is_empty() {
                return Err(format!("{}: no steps", t.name));
            }
            if let Some(bad) = t.steps.iter().find(|s| !STEPS.contains(&s.as_str())) {
                return Err(format!("{}: unknown step {bad}", t.name));
            }
        }
        Ok(list)
    }

    /// The steps of a target; a target the list does not know gets one `check` (an ad hoc run).
    #[must_use]
    pub fn steps_of(&self, name: &str) -> Vec<String> {
        self.target
            .iter()
            .find(|t| t.name == name)
            .map_or_else(|| vec!["check".into()], |t| t.steps.clone())
    }

    /// The matrix of the workflow as JSON: `[{"target":..,"runner":..,"steps":..}]` (`target` is the key the workflow uses).
    #[must_use]
    pub fn matrix_json(&self) -> String {
        let rows: Vec<serde_json::Value> = self
            .target
            .iter()
            .map(|t| serde_json::json!({"target": t.name, "runner": t.runner, "steps": t.steps.join(" ")}))
            .collect();
        serde_json::Value::Array(rows).to_string()
    }
}
