//! Pattern: Template Method – the fixed order of the publish: the list, the facts (each may stop it), then the one dispatch and the look
//! for the new run. Every sentence is a word key of the words file.

use std::time::Duration;

use super::{dispatch_command, show, Dispatch, Fact, Facts, KeyRef, RepoList, Report, Settings};
use crate::status::words::Words;
use fs_tool_sys::sys::{Clock, Runner};

/// Everything one publish needs.
pub struct Inputs<'a> {
    pub settings: &'a Settings,
    pub words: &'a Words,
    pub key_ref: &'a KeyRef,
    pub dry_run: bool,
    pub facts: &'a Facts<'a>,
    /// Runs the one `gh workflow run` write.
    pub runner: &'a dyn Runner,
    pub clock: &'a dyn Clock,
}

/// Runs the publish and says how it ended.
#[must_use]
pub fn execute(i: &Inputs) -> Report {
    match go(i) {
        Ok(report) | Err(report) => report,
    }
}

fn red(i: &Inputs, key: &str, args: &[&str]) -> Report {
    Report::Red(i.words.fill(key, args))
}

fn go(i: &Inputs) -> Result<Report, Report> {
    let s = i.settings;
    let text = i.facts.list_text(s).map_err(Report::Red)?;
    let list = RepoList::parse(&text).map_err(|line| red(i, "red.list-line", &[&line]))?;
    if list.is_empty() {
        return Err(red(i, "red.list-empty", &[]));
    }
    let cmd = dispatch_command(&Dispatch {
        settings: s,
        list: &list,
        key_ref: i.key_ref,
    });
    if i.dry_run {
        let count = list.len().to_string();
        return Ok(Report::DryRun(
            i.words
                .fill("dry.line", &[&count, i.key_ref.as_str(), &show(&cmd)]),
        ));
    }
    let runs = i
        .facts
        .runs(s, &s.repository, &s.workflow, false)
        .map_err(Report::Red)?;
    if let Fact::Yes(url) = i.facts.publish_in_flight(s).map_err(Report::Red)? {
        return Err(Report::Halt(i.words.fill("halt.in-flight", &[&url])));
    }
    let signing = i.facts.newest_signing(s).map_err(Report::Red)?;
    if signing.status != s.finished_status {
        return Err(Report::Halt(
            i.words.fill("halt.signing", &[&signing.html_url]),
        ));
    }
    let conclusion = signing.conclusion.clone().unwrap_or_default();
    if conclusion != s.success_conclusion {
        return Err(red(
            i,
            "red.signing-failed",
            &[&signing.html_url, &conclusion],
        ));
    }
    for name in list.names() {
        match i.facts.has_release(s, name.as_str()) {
            Fact::Yes(_) => {}
            Fact::No => return Err(red(i, "red.no-release", &[name.as_str()])),
            Fact::Unknown(why) => return Err(red(i, "red.unknown", &[&why])),
        }
    }
    let out = i
        .runner
        .run(&cmd)
        .map_err(|e| red(i, "red.dispatch", &[&e.to_string()]))?;
    if !out.ok() {
        return Err(red(i, "red.dispatch", &[&out.first_error()]));
    }
    let before = runs.iter().map(|r| r.id).max().unwrap_or(0);
    Ok(new_run(i, before))
}

/// Looks for the run that the dispatch made: the newest one above the newest id seen before it.
fn new_run(i: &Inputs, before: u64) -> Report {
    let s = i.settings;
    for attempt in 0..s.settle_attempts.max(1) {
        if attempt > 0 {
            i.clock.sleep(Duration::from_secs(s.settle_seconds));
        }
        if let Ok(runs) = i.facts.runs(s, &s.repository, &s.workflow, false) {
            if let Some(run) = runs.iter().filter(|r| r.id > before).max_by_key(|r| r.id) {
                return Report::Dispatched(run.html_url.clone());
            }
        }
    }
    let page = format!(
        "https://github.com/{}/actions/workflows/{}",
        s.repository, s.workflow
    );
    Report::Dispatched(i.words.fill("dispatched.pending", &[&page]))
}
