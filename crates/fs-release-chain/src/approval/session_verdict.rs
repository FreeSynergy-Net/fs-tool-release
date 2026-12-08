//! Pattern: Strategy – the kind "session verdict": a file that says `JA am <sha>`, and nothing that proves who wrote it.
//! Every session runs under one OS account and one GitHub bot: the author of a commit can write this file as easily as a
//! reviewer. This kind checks the commit the file names and keeps the content-address of the file; it never asks the
//! runner (`fs-release check-approval`) and never borrows its run id. Its floor is `shared`: never a public step.

use std::path::{self, Path};

use fs_kernel_registry::Keyed;

use crate::approval::verdict::{is_full_sha, relation, Relation, Verdict};
use crate::approval::{ApprovalVerifier, Proof, VerdictKind};
use crate::ctx::Ctx;
use crate::git::{self, short};
use crate::meta::Reach;
use crate::outcome::Stop;

/// The word of this kind in every record: it must say "unproven".
pub const SESSION_KIND: &str = "session-unproven";

/// The form of the required second line.
const SECOND_LINE: &str =
    "session-verdict reviewer=<role>(<session>) author=<role>(<session>) model=<word>";

/// A written statement of a session, not a proof of anything about its writer.
pub struct SessionVerdict;

impl Keyed for SessionVerdict {
    fn key(&self) -> &'static str {
        SESSION_KIND
    }
}

impl ApprovalVerifier for SessionVerdict {
    fn check(&self, ctx: &Ctx, head: &str) -> Result<Proof, Stop> {
        Ok(self.shown(ctx, head)?.0)
    }
}

impl VerdictKind for SessionVerdict {
    fn reach_floor(&self) -> Reach {
        Reach::Shared
    }

    fn caveat(&self) -> Option<&'static str> {
        Some("session-unproven proves nothing about who wrote the file")
    }

    /// The statement is the git blob id of the verdict file. The lines that are checked are read back from that blob, so
    /// what is recorded is what was read, also when the file changes during the run.
    fn shown(&self, ctx: &Ctx, head: &str) -> Result<(Proof, Option<String>), Stop> {
        let t = &ctx.target;
        let Some(file) = &t.verdict else {
            return Err(Stop::halt("review", "--verdict <file> of the review"));
        };
        if t.run_id.is_some() {
            return Err(Stop::red(format!(
                "--run-id belongs to the runner kind: `{SESSION_KIND}` has no run and records none"
            )));
        }
        let (blob, text) = content_addressed(ctx, file)?;
        let (approved, tree_equal) = read_first_line(ctx, file, &text, head)?;
        read_claims(&text).map_err(|why| Stop::red(format!("{}: {why}", file.display())))?;
        let proof = Proof {
            approved,
            // No run of anything: the word of the kind stands where the runner kind has its run id.
            run_id: SESSION_KIND.to_string(),
            tree_equal,
        };
        Ok((proof, Some(blob)))
    }
}

/// `git hash-object -w` of the file, then the content of exactly that blob.
fn content_addressed(ctx: &Ctx, file: &Path) -> Result<(String, String), Stop> {
    let missing = || {
        Stop::halt(
            "review",
            format!(
                "the verdict file {} (first line: JA am <sha>)",
                file.display()
            ),
        )
    };
    if !file.is_file() {
        return Err(missing());
    }
    // git runs in the worktree, the path of the caller is relative to where the tool was started.
    let full = path::absolute(file).map_err(|_| missing())?;
    let Some(full) = full.to_str() else {
        return Err(Stop::red("the path of the verdict file is not UTF-8"));
    };
    let dir = &ctx.target.repo_dir;
    let args = ["hash-object", "-w", "--no-filters", "--", full];
    let blob = git::out(ctx, dir, &args)?;
    if !is_full_sha(&blob) {
        return Err(Stop::red(format!(
            "git hash-object gave no blob id for {}",
            file.display()
        )));
    }
    let o = git::raw(ctx, dir, &["cat-file", "blob", &blob])?;
    if !o.ok() {
        return Err(Stop::red(format!("git cat-file: {}", o.first_error())));
    }
    Ok((blob, o.stdout))
}

/// `JA am <sha>` and not one word more (a condition is no JA), for the head or a commit with the same tree.
fn read_first_line(ctx: &Ctx, file: &Path, text: &str, head: &str) -> Result<(String, bool), Stop> {
    let not_the_form = || {
        Stop::red(format!(
            "{}: first line is not `JA am <40 hex>`",
            file.display()
        ))
    };
    let v = Verdict::parse(text);
    let Some(named) = v.sha else {
        return Err(not_the_form());
    };
    if !v.yes {
        return Err(Stop::halt(
            "review-no",
            format!("a new review of {} (verdict was not JA)", short(head)),
        ));
    }
    if text.lines().next().unwrap_or("").split_whitespace().count() != 3 {
        return Err(not_the_form());
    }
    let tree_equal = match relation(ctx, &named, head) {
        Relation::Same => false,
        Relation::TreeEqual => true,
        Relation::Other => {
            return Err(Stop::red(format!(
                "approval-stale: JA is for {}, the head is {} with another tree",
                short(&named),
                short(head)
            )));
        }
    };
    Ok((named, tree_equal))
}

/// A plain word: letters, digits, `.`, `_`, `-` (ASCII only, so two names that look alike are alike).
fn word(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

/// The session of `<role>(<session>)`.
fn session(name: &str) -> Option<&str> {
    let (role, rest) = name.split_once('(')?;
    let session = rest.strip_suffix(')')?;
    (word(role) && word(session)).then_some(session)
}

/// The second line. Reviewer, author and model are CLAIMS of whoever wrote the file. Refusing the same session as reviewer
/// and author compares two claims of one file: it catches an honest mistake, never a lie.
fn read_claims(text: &str) -> Result<(), String> {
    let line = text.lines().nth(1).unwrap_or("");
    let words: Vec<&str> = line.split_whitespace().collect();
    let not_the_form = || format!("second line is not `{SECOND_LINE}`");
    let ["session-verdict", reviewer, author, model] = words[..] else {
        return Err(not_the_form());
    };
    let reviewer = reviewer
        .strip_prefix("reviewer=")
        .and_then(session)
        .ok_or_else(not_the_form)?;
    let author = author
        .strip_prefix("author=")
        .and_then(session)
        .ok_or_else(not_the_form)?;
    if !model.strip_prefix("model=").is_some_and(word) {
        return Err(not_the_form());
    }
    if reviewer.eq_ignore_ascii_case(author) {
        return Err(format!(
            "reviewer and author claim the same session `{author}`: nobody reviews their own work"
        ));
    }
    Ok(())
}
