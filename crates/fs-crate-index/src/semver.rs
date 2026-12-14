//! Pattern: Strategy-free single implementation of the semver gate (ONE copy: the pull job in fs-crates and the early signal in the publisher repos both call it).
//!
//! Baseline = ALWAYS the newest (not yanked) version of the crate in the registry, taken as its unpacked `.crate`; never a git tag. Three cases:
//! 1. the registry is reachable and the crate has NO version: green, said visibly (`no baseline: first registry version`);
//! 2. the registry is reachable and the crate has a version: `cargo-semver-checks check-release --release-type <type> --baseline-root <unpacked .crate>`. The type is `major`
//!    (a break is allowed; the tool still builds both sides, so a tool error is RED) only if the version step allows it ([`crate::step`]), judged on the version in the
//!    manifest of the checked package (a `--version` that differs from it allows nothing); else `minor`;
//! 3. the registry is not reachable (clone fails, no `config.json`): RED with its own text, never confused with case 1.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, ensure, Context, Result};
use semver::Version;

use crate::skip_run::SkipRun;
use crate::{step, waiver};

/// The arguments of the gate (also of the subcommand `semver`).
#[derive(clap::Args, Clone)]
pub struct SemverArgs {
    /// The registry: a clone URL (cloned read only, shallow) or a checkout directory.
    #[arg(long)]
    pub registry: String,
    #[arg(long)]
    pub package: String,
    /// Source checkout of the new version (the workspace that holds the package).
    #[arg(long)]
    pub source: PathBuf,
    /// The new version; only versions older than this count as baseline (default: every version in the registry).
    #[arg(long)]
    pub version: Option<Version>,
    /// `cargo-semver-checks` binary (the subcommand needs it).
    #[arg(long)]
    pub semver_checks: Option<PathBuf>,
    /// Directory for the clone and the unpacked baseline; may be reused by later calls and may hold other files: each call clones into its own new subdirectory and removes only that again, nothing else in it is touched.
    #[arg(long)]
    pub work_dir: PathBuf,
}

/// What the gate found.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Case 1: the crate is not in the registry yet.
    NoBaseline,
    /// Case 2: compared with this version, green.
    Compared(Version),
    /// Case 2 with a version step that may break (baseline, new): the tool ran with `--release-type major`, green.
    BreakingStep(Version, Version),
    /// Case 2, but `cargo-semver-checks` was red and EVERY finding is covered by a one-time pass of `semver-waivers.toml`: green, with the reason (never silent).
    Waived(Version, String),
    /// A baseline exists but no `cargo-semver-checks` binary was given: NOT checked (never green: `scan` and the subcommand `semver` are RED then).
    NotRun(Version),
    /// A `semver-skip-package` line was validated (a generated pointer: the tool was NOT called, the pointer probe of the publisher CI is the check); green, said visibly.
    PointerSkipped(Version),
}

impl Outcome {
    /// One line for the log.
    #[must_use]
    pub fn line(&self, pkg: &str) -> String {
        match self {
            Self::NoBaseline => {
                format!("semver {pkg}: no baseline: first registry version (green)")
            }
            Self::Compared(b) => format!("semver {pkg}: compared with registry version {b}: green"),
            Self::BreakingStep(b, new) => format!(
                "semver {pkg}: compared with registry version {b}: green, breaking step to {new} (breaking changes are allowed, no lint was applied)"
            ),
            Self::Waived(b, why) => format!(
                "semver {pkg}: compared with registry version {b}: green ONLY BY A ONE-TIME PASS (semver-waivers.toml):\n{why}"
            ),
            Self::PointerSkipped(v) => format!(
                "semver {pkg} {v}: NOT checked here, generated pointer (semver-skip-package: shape byte-equal, CI job green): green"
            ),
            Self::NotRun(b) => {
                format!("semver {pkg}: NOT RUN (baseline {b} exists, no --semver-checks)")
            }
        }
    }
}

/// The directory of the registry; for a clone URL also the guard that removes the clone again (only what THIS call made).
fn registry_checkout(a: &SemverArgs) -> Result<(PathBuf, Option<tempfile::TempDir>)> {
    std::fs::create_dir_all(&a.work_dir)?;
    let (dir, guard) = if a.registry.contains("://") {
        // Every call clones into its OWN new directory below the work dir (never a fixed name): nothing that was already there is touched or deleted (a foreign `registry` stays
        // as it is), a clone of an earlier call is never reused (always a fresh read), and the work dir may be shared by several calls. The guard removes our own clone at the end.
        let tmp = tempfile::Builder::new()
            .prefix("registry-")
            .tempdir_in(&a.work_dir)
            .with_context(|| {
                format!(
                    "cannot create a clone directory in {}",
                    a.work_dir.display()
                )
            })?;
        let d = tmp.path().to_path_buf();
        let out = Command::new("git")
            .args(["clone", "-q", "--depth", "1", &a.registry])
            .arg(&d)
            .output()
            .context("cannot start git")?;
        ensure!(
            out.status.success(),
            "REGISTRY NOT REACHABLE ({}): {} (this is not \"no baseline\")",
            a.registry,
            String::from_utf8_lossy(&out.stderr).trim()
        );
        (d, Some(tmp))
    } else {
        (PathBuf::from(&a.registry), None)
    };
    reg_index::load_config(&dir).with_context(|| {
        format!(
            "REGISTRY NOT READABLE ({}): no config.json (this is not \"no baseline\")",
            a.registry
        )
    })?;
    Ok((dir, guard))
}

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

/// The version in the manifest of the checked package.
fn manifest_version(source: &Path, pkg: &str) -> Result<Version> {
    let doc = crate::manifest::metadata(source)?;
    let version = doc["packages"]
        .as_array()
        .and_then(|all| all.iter().find(|p| p["name"] == pkg))
        .and_then(|p| p["version"].as_str())
        .with_context(|| format!("package {pkg} is not in the source workspace"))?;
    Ok(version.parse()?)
}

/// Runs the gate.
///
/// # Errors
/// The registry is not reachable or not readable, the baseline `.crate` is missing, or `cargo-semver-checks` is red.
pub fn gate(a: &SemverArgs) -> Result<Outcome> {
    gate_with(a, &waiver::parse(waiver::SHIPPED)?)
}

/// Same as [`gate`] with the given one-time passes (the tests use their own).
///
/// # Errors
/// As [`gate`].
pub fn gate_with(a: &SemverArgs, passes: &[waiver::Waiver]) -> Result<Outcome> {
    gate_skipping(a, passes, None)
}

/// Same as [`gate_with`], and the registry INDEX gate (`scan`) also hands over the `semver-skip` lines. `None` = the call of `cargo-semver-checks` is exactly the default one:
/// the publisher-side [`gate`] / subcommand `semver` can never get a skip, because only `scan` builds a [`SkipRun`].
///
/// # Errors
/// As [`gate`]; also a stale line, K3 not green, or a skipped feature reachable from the passed ones ([`crate::skip_run`]).
pub fn gate_skipping(
    a: &SemverArgs,
    passes: &[waiver::Waiver],
    skip: Option<&SkipRun>,
) -> Result<Outcome> {
    check_manifest_lints(&a.source)?;
    if let Some(version) = skip
        .map(|s| s.begin_package(&a.package, &a.source))
        .transpose()?
        .flatten()
    {
        return Ok(Outcome::PointerSkipped(version));
    }
    let applied = skip
        .map(|s| s.begin(&a.package, &a.source))
        .transpose()?
        .flatten();
    let (reg, _clone) = registry_checkout(a)?;
    let pkg = &a.package;
    let all = reg_index::list(&reg, pkg, None)?;
    let published: Vec<Version> = all.iter().map(|p| p.vers.clone()).collect();
    let base = all
        .into_iter()
        .filter(|p| !p.yanked && a.version.as_ref().is_none_or(|v| &p.vers < v))
        .map(|p| p.vers)
        .max();
    let _ = std::fs::remove_file(reg.join(".cargo-index-lock"));
    let Some(base) = base else {
        return Ok(Outcome::NoBaseline);
    };
    let Some(bin) = &a.semver_checks else {
        return Ok(Outcome::NotRun(base));
    };
    let krate = reg.join(format!("crates/{pkg}/{pkg}-{base}.crate"));
    ensure!(
        krate.is_file(),
        "baseline {} is in the index but its .crate is missing",
        krate.display()
    );
    let into = a.work_dir.join(format!("baseline-{pkg}-{base}"));
    std::fs::create_dir_all(&into)?;
    let tar = Command::new("tar")
        .arg("-xzf")
        .arg(&krate)
        .arg("-C")
        .arg(&into)
        .output()
        .context("tar")?;
    ensure!(
        tar.status.success(),
        "cannot unpack the baseline {}",
        krate.display()
    );
    let new = manifest_version(&a.source, pkg)?;
    let breaking =
        a.version.as_ref().is_none_or(|v| v == &new) && step::may_break(&published, &new);
    let flags = match &applied {
        Some(x) => x.flags(pkg, &into.join(format!("{pkg}-{base}")))?,
        None => Vec::new(),
    };
    let out = Command::new(bin)
        .args(["semver-checks", "check-release", "--release-type"])
        .arg(if breaking { "major" } else { "minor" })
        .arg("--baseline-root")
        .arg(into.join(format!("{pkg}-{base}")))
        .args(["-p", pkg])
        .args(&flags)
        .current_dir(&a.source)
        .output()
        .context("cannot start cargo-semver-checks")?;
    if out.status.success() {
        if breaking {
            return Ok(Outcome::BreakingStep(base, new));
        }
        if let Some(v) = &a.version {
            // a green run has no finding: a pass for exactly this step matched nothing, which is an error
            waiver::settle(pkg, v, &base, &[], passes)
                .with_context(|| format!("semver gate RED for {pkg}"))?;
        }
        return Ok(Outcome::Compared(base));
    }
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    match waiver::decide(pkg, a.version.as_ref(), &base, &text, passes) {
        Ok(why) => Ok(Outcome::Waived(base, why)),
        Err(e) => bail!("semver gate RED for {pkg} against registry version {base} (no one-time pass covers it: {e:#}):\n{text}"),
    }
}

/// Path helper for callers: where the gate wants its work.
#[must_use]
pub fn work_for(dir: &Path, pkg: &str) -> PathBuf {
    dir.join(format!("semver-{pkg}"))
}
