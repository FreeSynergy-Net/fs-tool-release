//! Pattern: Guard (the checked branch must not switch the semver gate off by itself: any `cargo-semver-checks` table in a manifest of the source is RED).

use std::path::Path;

use anyhow::{ensure, Context, Result};

/// The lint level of `cargo-semver-checks` stands in the `Cargo.toml` of the CHECKED package, so a branch could switch the gate off by itself. Therefore every manifest of the
/// source is read first: ANY `cargo-semver-checks` table (`[package|workspace.metadata.cargo-semver-checks]`, `[lints|workspace.lints.cargo-semver-checks]`) is RED.
///
/// Not even `enum_variant_added = "warn"` is allowed (r3, review M3): with `warn` the tool reports the hit but does NOT fail, and the filter by type (only `BasicType` and
/// `CommandKind` may get a new variant, ADR 0093) is not built, so a new variant of any exhaustive enum (`ZoneKind`) would be green. Instead of that filter the gate has ONE-TIME passes as data (`semver-waivers.toml`, `waiver.rs`): exactly one crate version, lint and list of types, with a printed reason.
///
/// # Errors
/// A manifest has a `cargo-semver-checks` table.
pub fn check_manifest_lints(source: &Path) -> Result<()> {
    let mut stack = vec![source.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)? {
            let p = e?.path();
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_string();
            if p.is_dir() {
                if !matches!(name.as_str(), "target" | ".git" | ".cargo") {
                    stack.push(p);
                }
            } else if name == "Cargo.toml" {
                manifest_lints_ok(&p)?;
            }
        }
    }
    Ok(())
}

fn manifest_lints_ok(manifest: &Path) -> Result<()> {
    let text = std::fs::read_to_string(manifest)?;
    let doc: toml::Table = text
        .parse()
        .with_context(|| format!("{} is not TOML", manifest.display()))?;
    for (top, sub) in [
        ("package", "metadata"),
        ("workspace", "metadata"),
        ("lints", ""),
        ("workspace", "lints"),
    ] {
        let t = doc.get(top);
        let t = if sub.is_empty() {
            t
        } else {
            t.and_then(|t| t.get(sub))
        };
        ensure!(
            t.and_then(|t| t.get("cargo-semver-checks")).is_none(),
            "{}: a `cargo-semver-checks` table ({top}{}{sub}) changes the gate (no lint table is allowed, not even `warn`): the checked branch must not release itself",
            manifest.display(),
            if sub.is_empty() { "" } else { "." }
        );
    }
    Ok(())
}
