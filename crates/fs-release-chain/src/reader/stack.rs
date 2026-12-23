//! The stack: the state folder and one read through all layers.
//!
//! Pattern: Builder (the decorators in their fixed order over the raw source).

use super::{Answer, Cached, Counted, Gated, RawGh, ReaderProfile, Request, Source, Wall};
use fs_tool_sys::outcome::Stop;

/// The private state folder of the reader (`$XDG_STATE_HOME/freesynergy/github-reader`, else below `$HOME/.local/state`): created `0700`.
///
/// # Errors
/// [`Stop::Red`] when no folder can be named or made.
pub fn state_dir() -> Result<std::path::PathBuf, Stop> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty());
    let base = var("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| var("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state")))
        .ok_or_else(|| Stop::red("github reader: neither XDG_STATE_HOME nor HOME is set"))?;
    let dir = base.join("freesynergy").join("github-reader");
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(&dir)
        .map_err(|e| Stop::red(format!("github reader: {}: {e}", dir.display())))?;
    Ok(dir)
}

/// One read through all layers: counted, cached, gated (the order of the decorators is `Counted(Cached(Gated(raw)))`).
///
/// # Errors
/// [`Stop::Red`] when the read fails or the gate delays it (the line says `retry-after=<seconds>`).
pub fn read(
    runner: &dyn fs_tool_sys::sys::Runner,
    profile: &ReaderProfile,
    wall: &dyn Wall,
    dir: &std::path::Path,
    session: &str,
    request: &Request,
) -> Result<Answer, Stop> {
    Counted {
        inner: Cached {
            inner: Gated {
                inner: RawGh { runner },
                dir: dir.to_path_buf(),
                profile,
                wall,
            },
            dir: dir.join("cache"),
            profile,
            wall,
        },
        dir: dir.to_path_buf(),
        session: session.to_owned(),
        wall,
    }
    .get(request, None)
}

/// The reader setup of a real run: the shipped profile, the state folder, the session name from `FS_SESSION`.
///
/// # Errors
/// [`Stop::Red`] when no state folder can be named or made.
pub fn setup() -> Result<crate::ctx::ReaderSetup, Stop> {
    Ok(crate::ctx::ReaderSetup {
        profile: ReaderProfile::standard(),
        dir: state_dir()?,
        session: super::session_name(),
    })
}
