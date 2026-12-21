//! Pattern: Template Method (one plan from the platform row and the workspace: the crates with a binary target, each built alone with default features).

use cargo_metadata::Metadata;

use crate::rows::Platform;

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
