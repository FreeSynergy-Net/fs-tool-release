//! Pattern: Value object – the phase of a step of the build workflow: one of the closed words decide, build, land, release,
//! done. The phase of each step is DATA (`data/build-status-steps.toml`, `phase = "…"`); no table stands in code.

use serde::{Deserialize, Serialize};

/// The lane a step belongs to (CUT-build-workflow.md section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Decide,
    Build,
    Land,
    Release,
    Done,
}

impl Phase {
    /// The closed word of the phase (protocol, as on the wire).
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Phase::Decide => "decide",
            Phase::Build => "build",
            Phase::Land => "land",
            Phase::Release => "release",
            Phase::Done => "done",
        }
    }
}
