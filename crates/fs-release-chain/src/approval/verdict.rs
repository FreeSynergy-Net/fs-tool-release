//! Pattern: Value object – the first line of a review verdict (`JA am <40 hex>`) and how that commit relates to the head.

use std::fs;
use std::path::Path;

use crate::ctx::Ctx;
use crate::git;
use fs_tool_sys::outcome::Stop;

/// What the first line of the verdict file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// `true` for `JA`, `false` for anything else.
    pub yes: bool,
    /// The full commit sha named, when the line has one.
    pub sha: Option<String>,
}

/// How the commit named in the verdict relates to the head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Same,
    /// Another commit, identical tree: the content that was reviewed is the content that is released.
    TreeEqual,
    Other,
}

/// True for a full 40-character hex sha.
#[must_use]
pub fn is_full_sha(s: &str) -> bool {
    s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Verdict {
    /// Reads only the first line of `text`.
    #[must_use]
    pub fn parse(text: &str) -> Verdict {
        let first = text.lines().next().unwrap_or("");
        let mut w = first.split_whitespace();
        let yes = w.next().is_some_and(|x| x.eq_ignore_ascii_case("ja"));
        let sha = (w.next() == Some("am"))
            .then(|| w.next())
            .flatten()
            .filter(|s| is_full_sha(s))
            .map(str::to_string);
        Verdict { yes, sha }
    }

    /// Reads the verdict file.
    ///
    /// # Errors
    /// [`Stop::Halt`] `review` when the file does not exist or cannot be read.
    pub fn load(path: &Path) -> Result<(Verdict, String), Stop> {
        let text = fs::read_to_string(path).map_err(|_| {
            Stop::halt(
                "review",
                format!(
                    "the verdict file {} (first line: JA am <sha>)",
                    path.display()
                ),
            )
        })?;
        Ok((Verdict::parse(&text), text))
    }
}

/// The relation of `named` to `head`; a commit git does not know is `Other`.
#[must_use]
pub fn relation(ctx: &Ctx, named: &str, head: &str) -> Relation {
    if named == head {
        return Relation::Same;
    }
    let dir = &ctx.target.repo_dir;
    let tree = |s: &str| git::rev(ctx, dir, &format!("{s}^{{tree}}")).ok();
    match (tree(named), tree(head)) {
        (Some(a), Some(b)) if a == b => Relation::TreeEqual,
        _ => Relation::Other,
    }
}
