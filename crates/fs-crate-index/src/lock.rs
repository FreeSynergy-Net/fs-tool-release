//! Pattern: Command + Gate (make the `Cargo.lock` of a library repo from the registry `freesynergy`, and check a committed one against it).
//!
//! Why: a library repo does not track its lock (it is gitignored), but a release tag must build from a committed lock (`cargo package --locked`, rule T2). `lock` makes that lock the one
//! way: `cargo generate-lockfile` in a scratch copy of the tracked files (no target folder, no foreign lock), then the same checks as `--check`, then the file is written (and, with
//! `--commit`, committed in its OWN commit, the ignore line removed). `--check` is the gate: the committed lock is complete for the manifests (`cargo metadata --locked` leaves it
//! byte-equal) and every package of the registry `freesynergy` in it has exactly the version and checksum of its index line, not yanked. `--same-as <file>` adds a byte comparison with a
//! lock made elsewhere. A fresh resolution of crates.io drifts over time, so the gate never compares against a new resolution: it asks the lock only what the index can prove.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, ensure, Context, Result};

/// The index of the registry `freesynergy`.
const OWN_INDEX: &str = "https://github.com/FreeSynergy-Net/fs-crates";
/// The only other registry sources a lock may name: crates.io (git and sparse form).
const CRATES_IO: [&str; 2] = [
    "registry+https://github.com/rust-lang/crates.io-index",
    "sparse+https://index.crates.io/",
];

/// The arguments of `lock`.
#[derive(clap::Args, Clone)]
pub struct LockArgs {
    /// The workspace (git repository) of the library repo.
    #[arg(long, default_value = ".")]
    pub workspace: PathBuf,
    /// Checkout of the registry repo (git repository with the index files); the checksums of our crates are read there.
    #[arg(long)]
    pub registry_dir: PathBuf,
    /// Check the committed lock instead of making one.
    #[arg(long)]
    pub check: bool,
    /// With `--check`: the lock must also be byte-equal to this file.
    #[arg(long)]
    pub same_as: Option<PathBuf>,
    /// The index URL of the registry `freesynergy` (the tool's own constant by default, NEVER read from the checked workspace): lock sources are judged against it.
    #[arg(long, default_value = OWN_INDEX)]
    pub index_url: String,
    /// Folder for the scratch copy (never `/tmp`: it is RAM); a fresh folder inside it is made and removed.
    #[arg(long)]
    pub scratch_dir: PathBuf,
    /// Make: also commit the lock (its own commit, `git add -f`, the `Cargo.lock` ignore line removed; no push).
    #[arg(long)]
    pub commit: bool,
}

/// Runs `lock`; the returned text is the one line printed on success.
///
/// # Errors
/// Make: a tracked lock already exists, a tool fails, the index cannot prove a package. Check: no tracked lock, the lock needs an update, a checksum differs, a version is yanked or
/// missing in the index, `--same-as` differs.
pub fn lock(a: &LockArgs) -> Result<String> {
    if a.check {
        check(a)
    } else {
        make(a)
    }
}

fn make(a: &LockArgs) -> Result<String> {
    ensure!(
        !tracked(&a.workspace)?,
        "Cargo.lock is already tracked: use --check (a lock is made once, never replaced here)"
    );
    ensure!(
        !a.commit || a.same_as.is_none(),
        "--same-as belongs to --check"
    );
    let scratch = scratch_copy(&a.workspace, &a.scratch_dir)?;
    run(scratch.path(), "cargo", &["generate-lockfile"])?;
    let bytes = std::fs::read(scratch.path().join("Cargo.lock"))
        .context("generate-lockfile wrote no Cargo.lock")?;
    let n = verify_index(
        &bytes,
        &a.registry_dir,
        &format!("registry+{}", a.index_url),
        names_own(scratch.path()),
    )?;
    std::fs::write(a.workspace.join("Cargo.lock"), &bytes)?;
    if a.commit {
        unignore(&a.workspace)?;
        run(
            &a.workspace,
            "git",
            &["add", "-f", "Cargo.lock", ".gitignore"],
        )?;
        let msg = "Cargo.lock: the lock of the workspace, resolved against the freesynergy index and crates.io, tracked; the ignore line is gone";
        run(&a.workspace, "git", &["commit", "-q", "-m", msg])?;
    }
    Ok(format!(
        "made Cargo.lock ({} bytes, {n} own packages proven by the index)",
        bytes.len()
    ))
}

fn check(a: &LockArgs) -> Result<String> {
    ensure!(
        tracked(&a.workspace)?,
        "Cargo.lock is not tracked in {}: nothing to check",
        a.workspace.display()
    );
    let committed = git_show_lock(&a.workspace)?;
    let scratch = scratch_copy(&a.workspace, &a.scratch_dir)?;
    run(
        scratch.path(),
        "cargo",
        &["metadata", "--locked", "--format-version", "1"],
    )?;
    let after = std::fs::read(scratch.path().join("Cargo.lock"))?;
    ensure!(
        after == committed,
        "the committed Cargo.lock is not complete for the manifests (cargo would rewrite it)"
    );
    let n = verify_index(
        &committed,
        &a.registry_dir,
        &format!("registry+{}", a.index_url),
        names_own(scratch.path()),
    )?;
    if let Some(other) = &a.same_as {
        let want =
            std::fs::read(other).with_context(|| format!("cannot read {}", other.display()))?;
        ensure!(
            want == committed,
            "the committed Cargo.lock is not byte-equal to {}",
            other.display()
        );
    }
    Ok(format!(
        "committed Cargo.lock complete, {n} own packages match the index"
    ))
}

/// Every package of the own registry (`own_source`, `registry+<index url>`) in the lock must have its index line with the same checksum, not yanked. Returns how many were proven.
///
/// # Errors
/// A package is missing in the index, its checksum differs, it is yanked, a package comes from a source that is neither crates.io nor the own index, or no own package was proven while the manifests name the registry.
pub fn verify_index(
    lock_bytes: &[u8],
    registry_dir: &Path,
    own_source: &str,
    expects_own: bool,
) -> Result<usize> {
    let doc: toml::Value =
        toml::from_str(std::str::from_utf8(lock_bytes)?).context("Cargo.lock is not TOML")?;
    let mut proven = 0;
    for p in doc
        .get("package")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
    {
        let field = |k: &str| p.get(k).and_then(toml::Value::as_str).unwrap_or_default();
        let source = field("source");
        if source.is_empty() || CRATES_IO.contains(&source) {
            continue; // a workspace member (no source) or crates.io
        }
        ensure!(source == own_source, "`{}` {} comes from the source `{source}`: only crates.io and `{own_source}` are allowed", field("name"), field("version"));
        let (name, vers) = (field("name"), field("version"));
        let line = reg_index::list(registry_dir, name, None)
            .with_context(|| format!("`{name}` is not in the index"))?
            .into_iter()
            .find(|l| l.vers.to_string() == vers);
        let Some(line) = line else {
            bail!("`{name}` {vers} is in the lock but not in the index")
        };
        ensure!(!line.yanked, "`{name}` {vers} is yanked in the index");
        ensure!(
            line.cksum == field("checksum"),
            "`{name}` {vers}: checksum of the lock differs from the index line"
        );
        proven += 1;
    }
    ensure!(proven > 0 || !expects_own, "the manifests name the registry freesynergy but the lock holds no package from `{own_source}`: nothing was proven");
    Ok(proven)
}

/// True when a manifest of the tree names the registry `freesynergy` (then the lock must hold packages from it).
fn names_own(dir: &Path) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        let p = e.path();
        if p.is_dir() {
            return names_own(&p);
        }
        p.file_name().is_some_and(|n| n == "Cargo.toml")
            && std::fs::read_to_string(&p).is_ok_and(|t| {
                t.lines()
                    .any(|l| l.replace(' ', "").contains("registry=\"freesynergy\""))
            })
    })
}

fn tracked(ws: &Path) -> Result<bool> {
    let o = Command::new("git")
        .arg("-C")
        .arg(ws)
        .args(["ls-files", "--error-unmatch", "Cargo.lock"])
        .output()
        .context("cannot start git")?;
    Ok(o.status.success())
}

fn git_show_lock(ws: &Path) -> Result<Vec<u8>> {
    let o = Command::new("git")
        .arg("-C")
        .arg(ws)
        .args(["show", "HEAD:Cargo.lock"])
        .output()
        .context("cannot start git")?;
    ensure!(
        o.status.success(),
        "git show HEAD:Cargo.lock: the lock is tracked but not committed"
    );
    Ok(o.stdout)
}

/// A fresh folder inside `base` with the COMMITTED tree (`git archive HEAD`): an uncommitted or untracked file never decides the answer, and nothing lands in `/tmp`.
fn scratch_copy(ws: &Path, base: &Path) -> Result<tempfile::TempDir> {
    std::fs::create_dir_all(base).with_context(|| format!("cannot make {}", base.display()))?;
    let dir = tempfile::Builder::new().prefix("lock-").tempdir_in(base)?;
    let archive = Command::new("git")
        .arg("-C")
        .arg(ws)
        .args(["archive", "HEAD"])
        .output()
        .context("cannot start git")?;
    ensure!(
        archive.status.success(),
        "git archive HEAD failed in {}: {}",
        ws.display(),
        String::from_utf8_lossy(&archive.stderr).trim()
    );
    let mut tar = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(dir.path())
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .context("cannot start tar")?;
    std::io::Write::write_all(
        &mut tar.stdin.take().context("no tar stdin")?,
        &archive.stdout,
    )?;
    let out = tar.wait_with_output()?;
    ensure!(
        out.status.success(),
        "tar: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(dir)
}

/// Removes the line that ignores the lock from `.gitignore` (`/Cargo.lock` or `Cargo.lock`).
fn unignore(ws: &Path) -> Result<()> {
    let f = ws.join(".gitignore");
    let Ok(text) = std::fs::read_to_string(&f) else {
        return Ok(());
    };
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| !matches!(l.trim(), "/Cargo.lock" | "Cargo.lock"))
        .collect();
    std::fs::write(&f, kept.join("\n") + "\n")?;
    Ok(())
}

fn run(dir: &Path, prog: &str, args: &[&str]) -> Result<()> {
    let o = Command::new(prog)
        .current_dir(dir)
        .args(args)
        .output()
        .with_context(|| format!("cannot start {prog}"))?;
    ensure!(
        o.status.success(),
        "{prog} {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&o.stderr).trim()
    );
    Ok(())
}
