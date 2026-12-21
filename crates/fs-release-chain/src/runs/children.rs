//! Pattern: Command (the bodies) – child, spawn, result, plan, errors and done of the child runs of a `build` run. Which targets
//! apply is asked of the trait `TargetSource`, never decided here; the parent stores no child state, plan, errors and done are
//! read-only projections over the facts of the children (CUT-build-workflow.md section 2b).

use std::fs;
use std::path::Path;

use crate::origin::now_secs;
use crate::runs::actions::Shared;
use crate::runs::family::{Children, Why};
use crate::runs::merge::{merge, target_count};
use crate::runs::{
    depends, ErrorEntry, Head, KindSet, RunError, RunId, RunKind, RunRecord, Target, TargetResult,
    TargetSource, Verdict,
};

/// What the child commands share: the run commands' context plus the answer of the target source.
pub struct ChildCx<'a> {
    pub shared: &'a Shared<'a>,
    pub targets: &'a dyn TargetSource,
}

fn said(cx: &ChildCx, key: &str, args: &[&str]) -> String {
    cx.shared.words.fill(key, args)
}

fn get(cx: &ChildCx, id: &str) -> Result<RunRecord, RunError> {
    cx.shared
        .store
        .load(&RunId::parse(id)?)?
        .ok_or_else(|| RunError::new("err.no-run", &[id]))
}

fn parent_and_children(cx: &ChildCx, id: &str) -> Result<(RunRecord, Children), RunError> {
    let parent = get(cx, id)?;
    if parent.parent().is_some() {
        return Err(RunError::new("err.not-parent", &[id]));
    }
    let children = Children::of(parent.id(), &cx.shared.store.all()?);
    Ok((parent, children))
}

fn child_id(parent: &RunRecord, target: &Target, round: u32) -> Result<RunId, RunError> {
    let base = format!("{}-{}", parent.id().as_str(), target.as_str());
    RunId::parse(&if round > 1 {
        format!("{base}-{round}")
    } else {
        base
    })
}

fn make(
    cx: &ChildCx,
    parent: &RunRecord,
    children: &Children,
    target: &Target,
    depends_on: Vec<RunId>,
) -> Result<RunRecord, RunError> {
    let round = children.next_round(target);
    let id = child_id(parent, target, round)?;
    depends::check(&id, &depends_on, children.history())?;
    let kind_word = cx.shared.rules.child_kind();
    let kind = RunKind::parse(kind_word, &KindSet::from_words([kind_word]))?;
    Ok(RunRecord::child(
        parent,
        kind,
        id,
        target.clone(),
        round,
        depends_on,
        now_secs(),
    ))
}

/// The edges check, for tests of hand-edited records: see [`depends::check`].
///
/// # Errors
/// As [`depends::check`].
pub fn check_depends(own: &RunId, deps: &[RunId], siblings: &[RunRecord]) -> Result<(), RunError> {
    depends::check(own, deps, siblings)
}

/// Creates a child run of `target`. A target that already has a child gets a NEW child (a re-run) only when the newest one has a
/// result; the old children stay as history.
///
/// # Errors
/// A refusal: an unknown run or target, a target that does not apply, an open child, an unknown or cyclic dependency.
pub fn child(
    cx: &ChildCx,
    parent_id: &str,
    target: &str,
    depends_on: &[String],
) -> Result<Vec<String>, RunError> {
    let (parent, children) = parent_and_children(cx, parent_id)?;
    let target = Target::parse(target, cx.targets)?;
    if !cx.targets.applicable(parent.repo()).contains(&target) {
        return Err(RunError::new(
            "err.target-not-applicable",
            &[target.as_str(), parent.repo()],
        ));
    }
    if let Some(open) = children.newest_of(&target) {
        if open.round() > 0 && !has_result(open) {
            return Err(RunError::new("err.child-open", &[open.id().as_str()]));
        }
    }
    let deps = depends_on
        .iter()
        .map(|d| RunId::parse(d))
        .collect::<Result<Vec<_>, _>>()?;
    let record = make(cx, &parent, &children, &target, deps)?;
    cx.shared.store.save(&record)?;
    Ok(vec![child_line(cx, &record)])
}

fn has_result(child: &RunRecord) -> bool {
    child.results().next().is_some()
}

fn child_line(cx: &ChildCx, r: &RunRecord) -> String {
    let target = r.target().map_or("-", Target::as_str);
    said(
        cx,
        "runs.child",
        &[
            r.id().as_str(),
            target,
            r.parent().map_or("-", RunId::as_str),
        ],
    )
}

/// Creates every missing child for the targets the source lists for the package; existing children stay.
///
/// # Errors
/// An unknown run or the error of the store.
pub fn spawn(cx: &ChildCx, parent_id: &str) -> Result<Vec<String>, RunError> {
    let (parent, children) = parent_and_children(cx, parent_id)?;
    let mut lines = Vec::new();
    for target in cx.targets.applicable(parent.repo()) {
        if children.newest_of(&target).is_some() {
            continue;
        }
        let record = make(cx, &parent, &children, &target, Vec::new())?;
        cx.shared.store.save(&record)?;
        lines.push(child_line(cx, &record));
    }
    if lines.is_empty() {
        lines.push(said(cx, "runs.spawn-none", &[parent_id]));
    }
    Ok(lines)
}

/// Records the result of a child at exactly one head; an errors file is kept next to the record.
///
/// # Errors
/// An unknown child, a run that is no child, a bad head or errors file.
pub fn result(
    cx: &ChildCx,
    child_id: &str,
    head: &str,
    verdict: Verdict,
    errors_file: Option<&Path>,
) -> Result<Vec<String>, RunError> {
    let mut record = get(cx, child_id)?;
    if record.parent().is_none() {
        return Err(RunError::new("err.not-child", &[child_id]));
    }
    let head = Head::parse(head)?;
    if let Some(path) = errors_file {
        let name = path.display().to_string();
        let text = fs::read_to_string(path)
            .map_err(|e| RunError::new("err.io", &[&name, &e.to_string()]))?;
        let list = ErrorEntry::parse_list(&text, &name)?;
        cx.shared.store.save_errors(record.id(), &head, &list)?;
    }
    record.set_result(TargetResult::new(head.clone(), verdict));
    cx.shared.store.save(&record)?;
    Ok(vec![said(cx, "runs.result", &[child_id, head.as_str()])])
}

/// Which children must run now at `head` (read only).
///
/// # Errors
/// An unknown run or a bad head.
pub fn plan(cx: &ChildCx, parent_id: &str, head: &str) -> Result<Vec<String>, RunError> {
    let (_, children) = parent_and_children(cx, parent_id)?;
    let planned = children.plan(&Head::parse(head)?);
    if planned.is_empty() {
        return Ok(vec![said(cx, "plan.none", &[head])]);
    }
    Ok(planned
        .iter()
        .map(|p| {
            let (id, target) = (p.id.as_str(), p.target.as_str());
            match &p.why {
                Why::NoResult => said(cx, "plan.run", &[id, target]),
                Why::Red => said(cx, "plan.red", &[id, target]),
                Why::Waiting(on) => {
                    let on: Vec<&str> = on.iter().map(RunId::as_str).collect();
                    said(cx, "plan.waiting", &[id, target, &on.join(", ")])
                }
            }
        })
        .collect())
}

/// ONE merged, sorted list of the errors of all targets at `head` (read only).
///
/// # Errors
/// An unknown run, a bad head or a damaged errors file.
pub fn errors(cx: &ChildCx, parent_id: &str, head: &str) -> Result<Vec<String>, RunError> {
    let (_, children) = parent_and_children(cx, parent_id)?;
    let head = Head::parse(head)?;
    let mut per_target = Vec::new();
    for child in children.newest() {
        if let Some(target) = child.target() {
            per_target.push((target.clone(), cx.shared.store.errors(child.id(), &head)?));
        }
    }
    let merged = merge(&per_target);
    let mut lines: Vec<String> = merged
        .iter()
        .map(|m| {
            let targets: Vec<&str> = m.targets.iter().map(Target::as_str).collect();
            said(
                cx,
                "errors.line",
                &[
                    &m.entry.crate_name,
                    &m.entry.file,
                    &m.entry.line.to_string(),
                    &m.entry.message,
                    &targets.join(", "),
                ],
            )
        })
        .collect();
    lines.push(said(
        cx,
        "errors.count",
        &[
            &merged.len().to_string(),
            &target_count(&merged).to_string(),
        ],
    ));
    Ok(lines)
}

/// Done by facts at `head` (read only): every required child is green there; optional children never block.
///
/// # Errors
/// An unknown run or a bad head.
pub fn done(cx: &ChildCx, parent_id: &str, head: &str) -> Result<Vec<String>, RunError> {
    let (parent, children) = parent_and_children(cx, parent_id)?;
    let head = Head::parse(head)?;
    let wanted = cx.targets.applicable(parent.repo());
    let key = if children.is_done(&head, &wanted, cx.targets) {
        "done.yes"
    } else {
        "done.no"
    };
    Ok(vec![said(cx, key, &[parent_id, head.as_str()])])
}
