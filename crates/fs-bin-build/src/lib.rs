//! Pattern: Template Method (one plan from the platform row and the workspace: the crates with a binary target, each built alone with default features).
//!
//! The rows are DATA (`configs/bin-build/platforms.toml`); this crate reads them, picks the row of the running machine and plans one
//! `cargo build -p <crate> --bins` per binary crate. Planning is pure (no process), so it has tests; `main.rs` runs the plan.

use cargo_metadata::Metadata;
use serde::Deserialize;

/// A crate a platform does not build, with the reason.
#[derive(Debug, Deserialize)]
pub struct Skip {
    #[serde(rename = "crate")]
    pub name: String,
    pub reason: String,
}

/// One platform row.
#[derive(Debug, Deserialize)]
pub struct Platform {
    pub name: String,
    pub os: String,
    pub runner: String,
    #[serde(default)]
    pub skip: Vec<Skip>,
}

#[derive(Deserialize)]
struct Rows {
    platform: Vec<Platform>,
}

/// The rows of a data file.
///
/// # Errors
/// The text is not valid rows.
pub fn rows(text: &str) -> Result<Vec<Platform>, String> {
    toml::from_str::<Rows>(text)
        .map(|r| r.platform)
        .map_err(|e| format!("platform rows: {e}"))
}

/// One build to run.
#[derive(Debug, PartialEq, Eq)]
pub struct Build {
    pub package: String,
    pub args: Vec<String>,
}

/// What the plan says about a platform.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub builds: Vec<Build>,
    /// Crates left out by the row, with the reason (said in the report, never silent).
    pub skipped: Vec<(String, String)>,
}

/// The builds of `platform` over the workspace `meta`; `locked` adds `--locked`.
#[must_use]
pub fn plan(meta: &Metadata, platform: &Platform, locked: bool) -> Plan {
    let mut builds = Vec::new();
    let mut skipped = Vec::new();
    let mut names: Vec<_> = meta
        .workspace_packages()
        .into_iter()
        .filter(|p| p.targets.iter().any(|t| t.kind.iter().any(|k| k == "bin")))
        .map(|p| p.name.clone())
        .collect();
    names.sort();
    for name in names {
        if let Some(s) = platform.skip.iter().find(|s| s.name == name) {
            skipped.push((name, s.reason.clone()));
            continue;
        }
        let mut args: Vec<String> = ["build", "-p", &name, "--bins", "--message-format=short"]
            .iter()
            .map(ToString::to_string)
            .collect();
        if locked {
            args.push("--locked".into());
        }
        builds.push(Build {
            package: name,
            args,
        });
    }
    Plan { builds, skipped }
}
