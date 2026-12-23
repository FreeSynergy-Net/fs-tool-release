//! Pattern: none (two small readers of the deferral rule): the age of a tag and the warning line in the job summary.

use anyhow::{Context, Result};

use super::unit::Unit;

/// Hours since the commit of the tag (`git log -1 --format=%ct`); none when the date cannot be read (the limit then does not fire: said by the note, not guessed).
pub(super) fn age_hours(u: &Unit) -> Option<u64> {
    let out = std::process::Command::new("git")
        .args(["log", "-1", "--format=%ct", &u.commit])
        .current_dir(&u.dir)
        .output()
        .ok()?;
    let then: u64 = String::from_utf8_lossy(&out.stdout).trim().parse().ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(now.saturating_sub(then) / 3600)
}

/// A deferral as a warning in the job summary (never only in the log of a green run).
pub(super) fn summary_warning(summary: Option<&std::path::Path>, line: &str) -> Result<()> {
    use std::io::Write as _;
    let Some(path) = summary else { return Ok(()) };
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("cannot append to {}", path.display()))?;
    writeln!(f, "WARNING: {line}")?;
    Ok(())
}
