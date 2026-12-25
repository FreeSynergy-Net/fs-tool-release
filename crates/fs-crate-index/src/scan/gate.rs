//! Pattern: none (the source gate of the scan: the `fs-ci check-sources` call for a checkout without a tracked lock).

use std::path::Path;

use anyhow::{bail, ensure, Context, Result};

use super::ScanArgs;

/// The source gates for a checkout without a tracked lock (the lock would otherwise carry the rule): `fs-ci check-sources` in block mode; no binary or a finding is an error.
pub(super) fn source_gate(a: &ScanArgs, dir: &Path) -> Result<()> {
    let Some(bin) = &a.sources_gate else {
        bail!("no Cargo.lock is tracked (a library), so cargo package runs without --locked, and no --sources-gate binary was given: the source gates must run, not run is never green");
    };
    let out = std::process::Command::new(bin)
        .args(["check-sources"])
        .arg(dir)
        // the gate needs no GitHub access, and its stderr is shown in the error: it never gets the token of the scan step
        .env_remove("GH_TOKEN")
        .args(["--kind", "library", "--mode", "block", "--allow"])
        .arg(&a.allow)
        .output()
        .context("cannot start the source gate")?;
    ensure!(
        out.status.success(),
        "source gates red (no tracked Cargo.lock, so they carry the supply-chain rule), exit {}:\nstdout:\n{}\nstderr:\n{}",
        out.status
            .code()
            .map_or_else(|| "by signal".to_string(), |c| c.to_string()),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}
