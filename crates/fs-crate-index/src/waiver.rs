//! Pattern: Specification (a pass is a data record; the gate asks "does it cover this finding?"; no special-case logic per crate).
//!
//! The one-time passes of the semver gate. `semver-waivers.toml` lists (crate, version, baseline, lint, types, reason, `confirmed_by`). When `cargo-semver-checks` is red,
//! EVERY finding (lint + item, [`crate::finding`]) must be covered by a pass for exactly this crate, exactly this new version and exactly this baseline. One uncovered
//! finding, text that cannot be parsed, or a version that does not match = RED as before. A listed item of a pass for the checked step that matches no finding is RED too.
//! The reason is returned and printed by the gate: never silent.

use anyhow::{bail, ensure, Context, Result};
use semver::Version;

use crate::finding::{self, Finding};

/// The passes shipped with this tool (read at build time, so the tool of the checked branch is the tool of the action).
pub const SHIPPED: &str = include_str!("../semver-waivers.toml");

/// One pass.
#[derive(Debug, Clone)]
pub struct Waiver {
    pub krate: String,
    pub version: Version,
    pub baseline: Version,
    pub lint: String,
    /// The items of the findings, as [`crate::finding`] reads them (a type name, a full path, `<path> of trait <name>`).
    pub types: Vec<String>,
    pub reason: String,
    /// Who confirmed the pass.
    pub confirmed_by: Option<String>,
}

/// Parses a pass file.
///
/// # Errors
/// The text is not valid TOML of the expected shape.
pub fn parse(text: &str) -> Result<Vec<Waiver>> {
    let doc: toml::Table = text.parse().context("semver-waivers.toml is not TOML")?;
    let Some(list) = doc.get("waiver") else {
        return Ok(Vec::new());
    };
    let list = list
        .as_array()
        .context("`waiver` must be an array of tables")?;
    list.iter().map(one).collect()
}

fn text(t: &toml::Value, key: &str) -> Result<String> {
    Ok(t.get(key)
        .and_then(toml::Value::as_str)
        .with_context(|| format!("waiver: `{key}` missing or not a string"))?
        .to_string())
}

fn one(t: &toml::Value) -> Result<Waiver> {
    let types = t
        .get("types")
        .and_then(toml::Value::as_array)
        .context("waiver: `types` missing")?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_string)
                .context("waiver: a type is not a string")
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Waiver {
        krate: text(t, "crate")?,
        version: text(t, "version")?.parse()?,
        baseline: text(t, "baseline")?.parse()?,
        lint: text(t, "lint")?,
        types,
        reason: text(t, "reason")?,
        confirmed_by: t
            .get("confirmed_by")
            .map(|_| text(t, "confirmed_by"))
            .transpose()?,
    })
}

/// Decides a RED run. Returns the visible sentences if every finding is covered by a pass.
///
/// # Errors
/// A finding is not covered, a pass for this step matched nothing, or the output cannot be read.
pub fn decide(
    pkg: &str,
    new: Option<&Version>,
    base: &Version,
    out: &str,
    passes: &[Waiver],
) -> Result<String> {
    let Some(new) = new else {
        bail!("no pass: the new version is not known");
    };
    settle(pkg, new, base, &finding::read(out)?, passes)
}

/// Sets the findings of one run against the passes of exactly this step, in both directions (a green run has no findings).
///
/// # Errors
/// A finding has no pass, or an item of a pass for this step has no finding.
pub fn settle(
    pkg: &str,
    new: &Version,
    base: &Version,
    found: &[Finding],
    passes: &[Waiver],
) -> Result<String> {
    let step: Vec<&Waiver> = passes
        .iter()
        .filter(|w| w.krate == pkg && &w.version == new && &w.baseline == base)
        .collect();
    let mut why: Vec<String> = Vec::new();
    for Finding { lint, item } in found {
        let hit = step
            .iter()
            .find(|w| &w.lint == lint && w.types.contains(item));
        let Some(w) = hit else {
            bail!("finding `{lint}` on `{item}` has no pass for {pkg} {new} against {base}");
        };
        let mut line = format!(
            "passed on purpose ({pkg} {new} vs {base}, {lint}, {item}), because: {}",
            w.reason
        );
        if let Some(who) = &w.confirmed_by {
            line = format!("{line} (confirmed by {who})");
        }
        if !why.contains(&line) {
            why.push(line);
        }
    }
    for w in step {
        for item in &w.types {
            ensure!(
                found.iter().any(|f| f.lint == w.lint && &f.item == item),
                "the pass `{}` on `{item}` for {pkg} {new} against {base} matched nothing: remove or correct it",
                w.lint
            );
        }
    }
    Ok(why.join("\n"))
}
