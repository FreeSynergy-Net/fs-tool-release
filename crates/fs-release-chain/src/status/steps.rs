//! Pattern: Value object – the steps of the build workflow, read from data (`data/build-status-steps.toml`): the order, the
//! words of each step and the NAME of the predicate that says "done on these facts". No step list stands in code.

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::status::phase::Phase;

/// One step as the data describes it.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StepSpec {
    /// The number in the workflow (`1` … `13`).
    pub id: String,
    /// Word key of the title.
    pub title: String,
    /// Word key of who acts (machine, AI, advisor, person).
    pub actor: String,
    /// The phase (lane) of the step: decide, build, land, release or done.
    pub phase: Phase,
    /// The name of the predicate object that judges the step.
    #[serde(rename = "done-when")]
    pub done_when: String,
    /// An argument for the predicate (for example the word key of a card).
    #[serde(default)]
    pub arg: String,
}

#[derive(Deserialize)]
struct File {
    step: Vec<StepSpec>,
}

/// Reads the steps in order.
///
/// # Errors
/// A sentence when the file cannot be read, is damaged or lists no step.
pub fn load(path: &Path) -> Result<Vec<StepSpec>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// As [`load`], from text.
///
/// # Errors
/// A sentence when the text is damaged or lists no step.
pub fn parse(text: &str) -> Result<Vec<StepSpec>, String> {
    let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
    if file.step.is_empty() {
        return Err("no [[step]] listed".into());
    }
    Ok(file.step)
}
