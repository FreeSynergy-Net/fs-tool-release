//! Pattern: Strategy – the kind "advisor rows": the verdict table of the reviewers (`--verdict <file>`). The head needs a
//! standing YES row of this repo, every commit of `main..head` has to be covered or acknowledged, and a publication beyond
//! landing needs a row that grants the TAG. Like a session verdict it proves nothing about who wrote the file.

use fs_kernel_registry::Keyed;

use crate::approval::carry::{self, Carried};
use crate::approval::covered::{marked, shorts, uncovered};
use crate::approval::rows::{table, Row, Says};
use crate::approval::session_verdict::content_addressed;
use crate::approval::{tag_grant, ApprovalVerifier, Proof, VerdictKind};
use crate::ctx::Ctx;
use crate::git::short;
use crate::meta::Reach;
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::slug;

/// The word of this kind in every record: it must say "unproven".
pub const ROWS_KIND: &str = "advisor-rows-unproven";

/// The commands that only land a head (a first landing creates `main`, it is no tag). Every other publication (the tag and all that follows it) needs a TAG grant.
const LANDING: &[&str] = &["push", "merge-ff", FIRST_LANDING];

/// The command that creates `main`: no `main` exists to measure the commits against.
const FIRST_LANDING: &str = "first-landing";

/// Two notes of one proof, joined.
fn join(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(format!("{a};{b}")),
        (a, b) => a.or(b),
    }
}

/// The rows of the reviewers.
pub struct AdvisorRows;

impl Keyed for AdvisorRows {
    fn key(&self) -> &'static str {
        ROWS_KIND
    }
}

impl ApprovalVerifier for AdvisorRows {
    fn check(&self, ctx: &Ctx, head: &str) -> Result<Proof, Stop> {
        Ok(self.shown(ctx, head)?.0)
    }
}

/// The last row that decides about `head`: a YES of this repo, or a withdrawal.
pub(crate) fn standing<'a>(rows: &'a [Row], repo: &str, head: &str) -> Result<&'a Row, Stop> {
    let approves = |r: &Row| r.says(head) == Says::Yes && r.head() == Some(head) && r.about(repo);
    let last = rows.iter().rev().find(|r| r.withdraws(head) || approves(r));
    match last {
        None => Err(Stop::halt(
            "review",
            format!("a verdict row of {repo} that says YES for {}", short(head)),
        )),
        Some(r) if r.withdraws(head) => Err(Stop::halt(
            "review-no",
            format!(
                "a new YES row for {} (the last row withdraws it)",
                short(head)
            ),
        )),
        Some(r) => Ok(r),
    }
}

/// Every uncovered commit needs an acknowledgement; returns what was acknowledged.
fn acknowledged(ctx: &Ctx, open: &[String]) -> Result<Option<String>, Stop> {
    let (mut said, mut missing) = (Vec::new(), Vec::new());
    for commit in open {
        match ctx.acks.iter().find(|a| a.names(commit)) {
            Some(ack) if !marked(ctx, commit)? => said.push(ack.line(commit)),
            Some(_) => {
                return Err(Stop::red(format!(
                    "approval-marked: the message of {} says it must not land: no --ack lifts that",
                    short(commit)
                )));
            }
            None => missing.push(commit.clone()),
        }
    }
    if !missing.is_empty() {
        return Err(Stop::red(format!(
            "approval-uncovered: {} commit(s) without a YES row: {}",
            missing.len(),
            shorts(&missing)
        )));
    }
    Ok((!said.is_empty()).then(|| said.join(";")))
}

impl AdvisorRows {
    /// The rows file, read once: its blob id and its rows. The content that is judged is the
    /// content that is recorded.
    pub(crate) fn read(ctx: &Ctx) -> Result<(String, Vec<Row>), Stop> {
        let (blob, _, rows) = AdvisorRows::read_text(ctx)?;
        Ok((blob, rows))
    }

    /// As [`Self::read`], with the text too (the machine lines of a rebase carry stand in it).
    fn read_text(ctx: &Ctx) -> Result<(String, String, Vec<Row>), Stop> {
        let Some(file) = &ctx.target.verdict else {
            return Err(Stop::halt(
                "review",
                "--verdict <file> with the verdict rows",
            ));
        };
        let (blob, text) = content_addressed(ctx, file)?;
        let rows = table(&text);
        Ok((blob, text, rows))
    }

    /// What approves `head`: the verdict of its own standing row, or the carry of a rebased head (with a line that names it).
    fn approval(
        ctx: &Ctx,
        rows: &[Row],
        text: &str,
        head: &str,
    ) -> Result<(String, Option<Carried>), Stop> {
        let repo = slug::name(&ctx.target.slug);
        match standing(rows, repo, head) {
            Ok(row) => Ok((row.verdict.clone(), None)),
            Err(e) => match &e {
                Stop::Halt { reason, .. } if reason == "review" => {
                    match carry::inherit(ctx, rows, text, repo, head)? {
                        Some(c) => {
                            Ok(("YES to land ff, no tag (rebase carry)".to_string(), Some(c)))
                        }
                        None => Err(e),
                    }
                }
                _ => Err(e),
            },
        }
    }

    /// `publishing` names the command that is about to publish.
    fn judge(
        ctx: &Ctx,
        head: &str,
        publishing: Option<&str>,
    ) -> Result<(Proof, Option<String>), Stop> {
        let t = &ctx.target;
        if t.run_id.is_some() {
            return Err(Stop::red(format!(
                "--run-id belongs to the runner kind: `{ROWS_KIND}` has no run and records none"
            )));
        }
        let (blob, text, rows) = AdvisorRows::read_text(ctx)?;
        let repo = slug::name(&t.slug);
        let (verdict, carried) = AdvisorRows::approval(ctx, &rows, &text, head)?;
        if let Some(command) = publishing.filter(|c| !LANDING.contains(c)) {
            if !tag_grant::grants(&verdict, &t.tag()) {
                return Err(Stop::red(format!(
                    "tag-not-granted: {command} needs a row for {} that says TAG {}",
                    short(head),
                    t.tag()
                )));
            }
        }
        let mut open = uncovered(ctx, &rows, repo, head, publishing == Some(FIRST_LANDING))?;
        let mut said = None;
        if let Some(c) = &carried {
            open.retain(|commit| !c.commits.contains(commit));
            said = Some(format!(
                "rebase-carry {} -> {} CI {}",
                short(&c.old),
                short(head),
                c.run
            ));
        }
        let proof = Proof {
            approved: head.to_string(),
            run_id: ROWS_KIND.to_string(),
            tree_equal: false,
            acknowledged: join(said, acknowledged(ctx, &open)?),
        };
        Ok((proof, Some(blob)))
    }
}

impl VerdictKind for AdvisorRows {
    /// Landing and tagging are public steps; `[verdict-reach]` of the release repo decides how far rows are accepted.
    fn reach_floor(&self) -> Reach {
        Reach::Public
    }

    fn caveat(&self) -> Option<&'static str> {
        Some("advisor-rows-unproven proves nothing about who wrote the rows")
    }

    fn takes_acks(&self) -> bool {
        true
    }

    /// A standing YES row of this repo for exactly the head.
    fn reviewed(&self, ctx: &Ctx, head: &str) -> Result<(), Stop> {
        let (_, text, rows) = AdvisorRows::read_text(ctx)?;
        AdvisorRows::approval(ctx, &rows, &text, head).map(|_| ())
    }

    fn shown(&self, ctx: &Ctx, head: &str) -> Result<(Proof, Option<String>), Stop> {
        AdvisorRows::judge(ctx, head, None)
    }

    fn shown_for(
        &self,
        ctx: &Ctx,
        head: &str,
        command: &str,
    ) -> Result<(Proof, Option<String>), Stop> {
        AdvisorRows::judge(ctx, head, Some(command))
    }
}
