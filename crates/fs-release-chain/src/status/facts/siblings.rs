//! Pattern: Facade – the other open branches on the same base: only one of them can land fast-forward, the others rebase
//! after it lands (advisor 2 of the build workflow cut). Read from the remote-tracking refs of `unreviewed/*`.

use crate::approval::rows::Row;
use crate::ctx::Ctx;
use crate::git;
use crate::outcome::Stop;

/// The branch family that has open work.
const FAMILY: &str = "refs/remotes/origin/unreviewed";

/// Another open branch whose work starts from the same commit of the base branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sibling {
    pub branch: String,
    /// A standing YES row names its head: it is ahead of this branch in the queue to land.
    pub reviewed: bool,
}

/// The siblings of the branch at `head`; empty when anything cannot be read (the answer is a note, never a stop).
pub(super) fn read(ctx: &Ctx, head: &str, main: Option<&str>, rows: &[Row]) -> Vec<Sibling> {
    try_read(ctx, head, main, rows).unwrap_or_default()
}

fn try_read(ctx: &Ctx, head: &str, main: Option<&str>, rows: &[Row]) -> Result<Vec<Sibling>, Stop> {
    let Some(main) = main else {
        return Ok(Vec::new());
    };
    let dir = &ctx.target.repo_dir;
    let refspec = format!("+refs/heads/unreviewed/*:{FAMILY}/*");
    let fetched = git::raw(ctx, dir, &["fetch", "--quiet", "origin", &refspec])?;
    let _ = git::fetch(ctx, dir, &ctx.target.base);
    if !fetched.ok() {
        return Ok(Vec::new());
    }
    let base_of = |sha: &str| git::out(ctx, dir, &["merge-base", main, sha]);
    let mine = base_of(head)?;
    let list = git::out(
        ctx,
        dir,
        &[
            "for-each-ref",
            "--format=%(refname:strip=3)\t%(objectname)",
            FAMILY,
        ],
    )?;
    let repo = crate::slug::name(&ctx.target.slug);
    let mut found = Vec::new();
    for (name, sha) in list.lines().filter_map(|l| l.split_once('\t')) {
        if name == ctx.target.branch || sha == head {
            continue;
        }
        // Landed branches have their head on the base: nothing is left of them to wait for.
        if base_of(sha).is_ok_and(|base| base == mine && base != sha) {
            let reviewed = rows.iter().any(|r| {
                r.head() == Some(sha)
                    && r.about(repo)
                    && r.says(sha) == crate::approval::rows::Says::Yes
            });
            found.push(Sibling {
                branch: name.to_string(),
                reviewed,
            });
        }
    }
    Ok(found)
}
