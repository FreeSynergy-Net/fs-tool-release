//! Pattern: Command (the bodies) – start, note, list and show of a run, each returning the lines to print as sentences of the
//! words file. The store is the trait object, so the real store of the object layer slots in later.

use std::path::Path;

use crate::origin::now_secs;
use crate::runs::{
    KindOf, KindSet, ObjectKind, RunError, RunId, RunKind, RunRecord, RunRules, RunStore, UsedBy,
    WhatIsIt,
};
use crate::status::words::Words;
use fs_tool_sys::slug;

/// The note word that stands for the three-part line.
const LINE_WORD: &str = "what-is-it";

/// What the actions share.
pub struct Shared<'a> {
    pub rules: &'a RunRules,
    pub store: &'a dyn RunStore,
    pub words: &'a Words,
    pub release_dir: &'a Path,
}

/// What `note` was given beside the id and the word.
pub struct Given<'a> {
    pub value: Option<&'a str>,
    pub object_kind: Option<&'a str>,
    pub used_by: &'a [String],
    pub single_user_reason: Option<&'a str>,
    pub kind_of: Option<&'a str>,
}

fn said(ctx: &Shared, key: &str, args: &[&str]) -> String {
    ctx.words.fill(key, args)
}

fn get(ctx: &Shared, id: &str) -> Result<RunRecord, RunError> {
    ctx.store
        .load(&RunId::parse(id)?)?
        .ok_or_else(|| RunError::new("err.no-run", &[id]))
}

/// Creates the record of a run.
///
/// # Errors
/// A refusal: a bad repo or branch, a kind that is no `build*` workflow, a second run of the repo and branch.
pub fn start(
    ctx: &Shared,
    kind: &str,
    repo: &str,
    branch: &str,
    task: Option<&str>,
) -> Result<Vec<String>, RunError> {
    slug::validate(repo).map_err(|e| RunError::new("err.repo", &[repo, &e]))?;
    slug::validate_branch(branch).map_err(|e| RunError::new("err.branch", &[branch, &e]))?;
    let kinds = KindSet::read(
        &ctx.rules.workflows_of(ctx.release_dir),
        ctx.rules.kind_prefix(),
    )?;
    let kind = RunKind::parse(kind, &kinds)?;
    let id = RunId::of(repo, branch)?;
    if ctx.store.find(repo, branch)?.is_some() {
        return Err(RunError::new("err.duplicate", &[id.as_str(), repo, branch]));
    }
    let record = RunRecord::new(id, kind, repo, branch, task, now_secs());
    ctx.store.save(&record)?;
    Ok(vec![line(ctx, "runs.started", &record)])
}

/// Sets a note fact or the `what-is-it` line.
///
/// # Errors
/// A refusal: an unknown run, a word the profile does not have, a missing or bad part.
pub fn note(ctx: &Shared, id: &str, word: &str, given: &Given) -> Result<Vec<String>, RunError> {
    let mut record = get(ctx, id)?;
    if word == LINE_WORD {
        record.set_what_is_it(line_of(ctx.rules, given)?);
    } else {
        let value = given
            .value
            .ok_or_else(|| RunError::new("err.note-empty", &[word]))?;
        record.set_note(word, value, ctx.rules)?;
    }
    ctx.store.save(&record)?;
    Ok(vec![said(ctx, "runs.noted", &[id, word])])
}

fn line_of(rules: &RunRules, given: &Given) -> Result<WhatIsIt, RunError> {
    let (Some(object), Some(kind_of)) = (given.object_kind, given.kind_of) else {
        return Err(RunError::new("err.parts", &[]));
    };
    Ok(WhatIsIt::new(
        ObjectKind::parse(object, &rules.what_is_it)?,
        UsedBy::parse(given.used_by, given.single_user_reason, &rules.what_is_it)?,
        KindOf::parse(kind_of)?,
    ))
}

/// One line per run.
///
/// # Errors
/// The error of the store.
pub fn list(ctx: &Shared) -> Result<Vec<String>, RunError> {
    let all = ctx.store.all()?;
    if all.is_empty() {
        return Ok(vec![said(ctx, "runs.none", &[])]);
    }
    Ok(all.iter().map(|r| line(ctx, "runs.line", r)).collect())
}

/// Every fact of one run.
///
/// # Errors
/// An unknown run or the error of the store.
pub fn show(ctx: &Shared, id: &str) -> Result<Vec<String>, RunError> {
    let r = get(ctx, id)?;
    let mut out = vec![line(ctx, "runs.line", &r)];
    out.push(said(ctx, "show.task", &[r.task().unwrap_or("-")]));
    out.push(said(ctx, "show.started", &[&r.started().to_string()]));
    for word in ctx.rules.note_words() {
        let fact = r.note(word).unwrap_or("-");
        out.push(said(ctx, "show.note", &[word, fact]));
    }
    let what = r
        .what_is_it()
        .map_or_else(|| "-".to_string(), WhatIsIt::summary);
    out.push(said(ctx, "show.what-is-it", &[&what]));
    Ok(out)
}

/// The run as the closed JSON of the run wire: the steps are projected from the facts of the clone in `repo_dir`.
///
/// # Errors
/// An unknown run, or the sentence of the status projection when the facts cannot be read.
pub fn show_json(
    ctx: &Shared,
    id: &str,
    repo_dir: &std::path::Path,
    runs_dir: Option<&std::path::Path>,
    language: &str,
) -> Result<Vec<String>, RunError> {
    let r = get(ctx, id)?;
    let common = crate::args::Common::for_look(
        repo_dir.to_path_buf(),
        ctx.release_dir.to_path_buf(),
        runs_dir.map(std::path::Path::to_path_buf),
    );
    let status = crate::status::run::read(
        &crate::status::run::Request {
            common: &common,
            repo: r.repo(),
            branch: r.branch(),
            language,
            format: crate::status::run::Format::Json,
        },
        &fs_tool_sys::sys::SystemRunner::default(),
        &fs_tool_sys::sys::SystemClock::new(),
    )
    .map_err(|e| RunError::new("err.read", &[&e]))?;
    Ok(vec![status.json()])
}

fn line(ctx: &Shared, key: &str, r: &RunRecord) -> String {
    said(
        ctx,
        key,
        &[r.id().as_str(), r.kind().as_str(), r.repo(), r.branch()],
    )
}
