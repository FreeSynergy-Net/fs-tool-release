//! Pattern: Template method (the fixed frame around every command: reach, approval, run, log; the commands only fill in the work).

use std::collections::BTreeMap;

use crate::approval;
use crate::audit;
use crate::ctx::Ctx;
use crate::git::{self, short};
use crate::ledger::{Entry, Ledger};
use crate::meta::{Reach, Risk};
use crate::preapproved::{require_verdict_reach, Preapproved};
use crate::registry;
use crate::steps::Frame;
use fs_tool_sys::outcome::{Note, Outcome, Stop};

/// What has to hold before the first command; returns the list of `origin/main` read once for the whole run (none at
/// local reach).
fn preflight(ctx: &Ctx) -> Result<Option<Preapproved>, Stop> {
    let t = &ctx.target;
    approval::known(&ctx.verdict_kind, !ctx.acks.is_empty())?;
    fs_tool_sys::slug::validate_branch(&t.base).map_err(Stop::red)?;
    if t.branch == t.base {
        return Err(Stop::red(format!(
            "{} is the base branch: the chain releases a branch, main only moves by merge-ff",
            t.base
        )));
    }
    if t.fake && ctx.reach != Reach::Local {
        return Err(Stop::red(
            "fake gates mode cannot publish: use --reach local",
        ));
    }
    let list = if ctx.reach == Reach::Local {
        None
    } else {
        let list = Preapproved::load(ctx)?;
        list.admit(ctx, &t.slug, &t.catalog_slug, ctx.reach)?;
        Some(list)
    };
    let on = git::out(ctx, &t.repo_dir, &["symbolic-ref", "--short", "HEAD"])?;
    if on == t.branch {
        Ok(list)
    } else {
        Err(Stop::red(format!(
            "{} has {on} checked out, not {}",
            t.repo_dir.display(),
            t.branch
        )))
    }
}

/// A command that finished: its note and the commit it ran for.
struct Finished {
    note: Note,
    head: String,
}

/// A command that stopped: why, the commit it ran for (empty before one is known) and, for a publication that was started,
/// what the run log has to say about its approval.
struct Stopped {
    head: String,
    why: Stop,
    data: BTreeMap<String, String>,
}

impl Stopped {
    fn at(head: &str, why: Stop) -> Stopped {
        Stopped {
            head: head.to_string(),
            why,
            data: BTreeMap::new(),
        }
    }
}

/// One line of a plan: the id it is logged under and the command it runs (one command may appear twice, e.g. `all-green`
/// on the branch and again on main).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub id: String,
    pub command: String,
}

impl Call {
    /// A call whose id is the command name.
    #[must_use]
    pub fn named(name: &str) -> Call {
        Call {
            id: name.into(),
            command: name.into(),
        }
    }
}

/// One command inside the frame.
fn one(
    ctx: &Ctx,
    ledger: &Ledger,
    list: Option<&Preapproved>,
    call: &Call,
) -> Result<Finished, Stopped> {
    let (name, at) = (call.id.as_str(), |s: Stop| Stopped::at("", s));
    let Some(step) = registry::find(&call.command) else {
        return Err(at(Stop::red(format!("unknown command {}", call.command))));
    };
    let meta = step.meta();
    if meta.reach > ctx.reach {
        return Err(at(Stop::halt(
            "reach-limit",
            format!(
                "--reach {} for {} (this run may touch {})",
                meta.reach.word(),
                name,
                ctx.reach.word()
            ),
        )));
    }
    let head = git::rev(ctx, &ctx.target.repo_dir, "HEAD").map_err(at)?;
    if meta.reach >= Reach::Shared
        && !git::out(
            ctx,
            &ctx.target.repo_dir,
            &["status", "--porcelain", "--untracked-files=no"],
        )
        .map_err(at)?
        .is_empty()
    {
        return Err(Stopped::at(
            &head,
            Stop::red(format!(
                "worktree {} has uncommitted changes: what is released must be what was checked",
                ctx.target.repo_dir.display()
            )),
        ));
    }
    let approved = if meta.risk == Risk::Publish {
        let a = approval::verify_publish(ctx, &head, meta.name)
            .map_err(|why| Stopped::at(&head, why))?;
        require_verdict_reach(list, &a, &meta).map_err(|why| Stopped::at(&head, why))?;
        Some(a)
    } else {
        None
    };
    if let Some(a) = &approved {
        // The intention is on record BEFORE the step runs; when the log cannot be written the step does not run.
        audit::record(ctx, &audit::line(ctx, a, &head, &meta, "start"))
            .map_err(|why| Stopped::at(&head, why))?;
    }
    let frame = Frame {
        ctx,
        ledger,
        head: &head,
    };
    let result = step.run(&frame);
    let mut data = BTreeMap::new();
    if let Some(a) = approved {
        let word = match &result {
            Ok(_) => "ok",
            Err(Stop::Halt { .. }) => "halt",
            Err(Stop::Red { .. }) => "red",
        };
        if let Err(why) = audit::record(ctx, &audit::line(ctx, &a, &head, &meta, word)) {
            return Err(Stopped::at(&head, why));
        }
        data.extend(a.record().into_iter().map(|(k, v)| (k.into(), v.into())));
    }
    match result {
        Ok(mut note) => {
            note.data.append(&mut data);
            Ok(Finished { note, head })
        }
        Err(why) => Err(Stopped { head, why, data }),
    }
}

fn log(
    ledger: &Ledger,
    step: &str,
    sha: &str,
    result: &str,
    detail: &str,
    data: BTreeMap<String, String>,
) -> Result<(), Stop> {
    if sha.is_empty() {
        return Ok(());
    }
    ledger.append(&Entry {
        step: step.into(),
        sha: sha.into(),
        result: result.into(),
        detail: detail.into(),
        data,
    })
}

/// Runs the named commands in order and stops at the first halt or red. Every result is written to the run log.
#[must_use]
pub fn execute(ctx: &Ctx, ledger: &Ledger, names: &[String]) -> Outcome {
    let calls: Vec<Call> = names.iter().map(|n| Call::named(n)).collect();
    execute_calls(ctx, ledger, &calls)
}

/// Like [`execute`] for a plan from a chain file, where an id may differ from its command.
#[must_use]
pub fn execute_calls(ctx: &Ctx, ledger: &Ledger, calls: &[Call]) -> Outcome {
    let approvals = match preflight(ctx) {
        Ok(list) => list,
        Err(stop) => return Outcome::from_stop("preflight", stop),
    };
    let mut last = (String::new(), String::new());
    for call in calls {
        let name = &call.id;
        match one(ctx, ledger, approvals.as_ref(), call) {
            Ok(Finished { note, head }) => {
                if let Err(stop) = log(ledger, name, &head, "ok", &note.text, note.data) {
                    return Outcome::from_stop(name, stop);
                }
                last = (head, note.text);
            }
            Err(Stopped {
                head,
                why: stop,
                data,
            }) => {
                let (result, detail) = match &stop {
                    Stop::Halt { reason, needs } => ("halt", format!("{reason}: {needs}")),
                    Stop::Red { line } => ("red", line.clone()),
                };
                let _ = log(ledger, name, &head, result, &detail, data);
                return Outcome::from_stop(name, stop);
            }
        }
    }
    let t = &ctx.target;
    let summary = if calls.len() == 1 {
        format!("{} {}", calls[0].id, last.1)
    } else {
        let version = if t.version.is_empty() {
            String::new()
        } else {
            format!(" v{}", t.version)
        };
        format!(
            "{}{version} {} steps={} next: user-test",
            t.slug,
            short(&last.0),
            calls.len()
        )
    };
    Outcome::Done { summary }
}
