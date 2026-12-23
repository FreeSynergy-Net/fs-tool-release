//! Pattern: Facade – ONE action for the first `main` of a repo: create `main` at the root commit under two advisors' "create main" rows, then move it forward to the rowed head. `main` never rests at the root.
//! The trust root of a repo is never one row: the root is rowed by two DIFFERENT advisors, the head by the normal landing rows; the identity of ALL commits, the org floors and green CI at the head all hold first.

use std::collections::BTreeSet;

use crate::approval::{self, create_main, AdvisorRows};
use crate::gh::gh;
use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::org_rule;
use crate::steps::{Frame, Identity, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};
use fs_tool_sys::slug;

/// The rule types a ruleset must hold on the new `main` (no force push, no deletion, required checks); data of the rule, one place.
const REQUIRED_RULES: &[&str] = &["non_fast_forward", "deletion", "required_status_checks"];

/// Creates `main` at the root of the head under the root rows, moves it to the head, and checks the ruleset.
pub struct FirstLanding;

impl Step for FirstLanding {
    fn meta(&self) -> Meta {
        Meta {
            name: "first-landing",
            risk: Risk::Publish,
            reach: Reach::Public,
            preview: "{{base}} is created at the root commit of {{sha}} (two advisors' 'create main' rows) and moved forward to {{sha}}.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        super::require_current_org(f)?;
        let t = &f.ctx.target;
        if let Some(at) = git::remote_branch(f.ctx, &t.repo_dir, &t.base)? {
            return if at == f.head {
                check_ruleset(f)
                    .map(|()| Note::text(format!("{} is at {} already", t.base, short(f.head))))
            } else {
                Err(Stop::red(format!(
                    "{} exists on the remote (at {}): this is not a first landing, use merge-ff",
                    t.base,
                    short(&at)
                )))
            };
        }
        no_branch_at_all(f)?;
        let facts = org_rule::facts(f.ctx, &t.slug)?;
        org_rule::admit(&org_rule::record_path(&t.release_dir), &t.slug, &facts)?;
        let root = single_root(f)?;
        let (_, rows) = AdvisorRows::read(f.ctx)?;
        if !create_main::allowed(&rows, slug::name(&t.slug), &root) {
            return Err(Stop::red(format!(
                "create-main-rows: {} needs two rows of two different advisors saying 'YES to create main' at exactly the root commit {}",
                slug::name(&t.slug),
                short(&root)
            )));
        }
        approval::reviewed(f.ctx, f.head)?;
        Identity.run(f)?;
        super::all_green::judge_head(f, None, false, crate::green::Gate::Land)?;
        super::full_run::require(f)?;
        super::frozen_guard::require(f)?;
        check_ruleset(f)?; // before the first push: a missing rule leaves the remote without a branch
        push(f, &root, "the root commit")?;
        push(f, f.head, "the rowed head")?;
        check_ruleset(f)?;
        switch_default(f)?;
        Ok(Note::text(format!(
            "{} created at {} and moved to {}",
            t.base,
            short(&root),
            short(f.head)
        )))
    }
}

/// The remote has no `main` (checked by the caller) and no branch the API names as the default or called `master`: a repo with another default branch is not a first landing.
fn no_branch_at_all(f: &Frame) -> Result<(), Stop> {
    let t = &f.ctx.target;
    if git::remote_branch(f.ctx, &t.repo_dir, "master")?.is_some() {
        return Err(Stop::red(
            "master exists on the remote: not a first landing",
        ));
    }
    let name = default_branch(f)?;
    let name = name.as_str();
    let Some(tip) = git::remote_branch(f.ctx, &t.repo_dir, name)? else {
        return Ok(());
    };
    // An EMPTY repo makes the first pushed branch the default, and this step needs a pushed head for the CI look before it creates `main`: the
    // default is accepted when it is the head's OWN bundle branch at exactly the head (Strategy decision 23.12., option a). Any other
    // existing default branch means the repo has history of its own: not a first landing.
    if name == t.branch && name.starts_with("unreviewed/") && tip == f.head {
        return Ok(());
    }
    Err(Stop::red(format!(
        "the API names {name} as the default branch and it exists: not a first landing, use merge-ff"
    )))
}

/// The default branch of the repo as the API names it; a failed or empty answer is a halt (never silently fine).
fn default_branch(f: &Frame) -> Result<String, Stop> {
    let t = &f.ctx.target;
    let q = format!("repos/{}", t.slug);
    let o = gh(f.ctx, &["api", &q, "--jq", ".default_branch"])?;
    let name = o.stdout.trim().to_string();
    if !o.ok() || name.is_empty() {
        return Err(Stop::halt(
            "first-landing-facts",
            format!(
                "the default branch of {} cannot be read: {}",
                t.slug,
                if o.ok() {
                    "empty answer".to_string()
                } else {
                    o.first_error()
                }
            ),
        ));
    }
    Ok(name)
}

/// When the default branch of the repo is still the head's own bundle branch, the default moves to `main` (repo admin; `gh api -X PATCH`)
/// and is read AGAIN: a new repo must not keep an unreviewed default, so a failed read, a refused PATCH or a default that is not `main`
/// afterwards halts as `first-landing-default`.
fn switch_default(f: &Frame) -> Result<(), Stop> {
    let t = &f.ctx.target;
    if default_branch(f)? == t.base {
        return Ok(());
    }
    let q = format!("repos/{}", t.slug);
    let set = format!("default_branch={}", t.base);
    let o = gh(f.ctx, &["api", "-X", "PATCH", &q, "-f", &set])?;
    if !o.ok() {
        return Err(Stop::halt(
            "first-landing-default",
            format!(
                "{} has main now, but its default branch could not be switched (repo admin needed): {}",
                t.slug,
                o.first_error()
            ),
        ));
    }
    let now = default_branch(f)?;
    if now == t.base {
        Ok(())
    } else {
        Err(Stop::halt(
            "first-landing-default",
            format!(
                "{} still names {now} as the default branch after the switch",
                t.slug
            ),
        ))
    }
}

/// The ONE root commit of the head (a head with several roots is refused: the trust root must be one commit).
fn single_root(f: &Frame) -> Result<String, Stop> {
    let t = &f.ctx.target;
    let text = git::out(f.ctx, &t.repo_dir, &["rev-list", "--max-parents=0", f.head])?;
    let roots: BTreeSet<&str> = text.split_whitespace().collect();
    match roots.len() {
        1 => Ok((*roots.iter().next().unwrap_or(&"")).to_string()),
        n => Err(Stop::red(format!(
            "the head {} has {n} root commits; the first landing needs exactly one",
            short(f.head)
        ))),
    }
}

/// `git push origin <sha>:refs/heads/<base>` without force; a rejection is red.
fn push(f: &Frame, sha: &str, what: &str) -> Result<(), Stop> {
    let t = &f.ctx.target;
    let spec = format!("{sha}:refs/heads/{}", t.base);
    let o = git::raw(f.ctx, &t.repo_dir, &["push", "origin", &spec])?;
    if o.ok() {
        Ok(())
    } else {
        Err(Stop::red(format!(
            "first-landing: the push of {what} {} was rejected: {}",
            short(sha),
            o.first_error()
        )))
    }
}

/// Before the first push AND after the last one the ruleset of the repo must cover `main` (no force push, no deletion, required checks): otherwise the new `main` is unprotected and the step is RED, named.
fn check_ruleset(f: &Frame) -> Result<(), Stop> {
    let t = &f.ctx.target;
    let q = format!("repos/{}/rules/branches/{}", t.slug, t.base);
    let o = gh(f.ctx, &["api", &q, "--jq", "map(.type)|join(\" \")"])?;
    if !o.ok() {
        return Err(Stop::halt(
            "first-landing-ruleset",
            format!(
                "the rules of {} on {} cannot be read: {}",
                t.slug,
                t.base,
                o.first_error()
            ),
        ));
    }
    let have: BTreeSet<&str> = o.stdout.split_whitespace().collect();
    let missing: Vec<&str> = REQUIRED_RULES
        .iter()
        .copied()
        .filter(|r| !have.contains(r))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(Stop::red(format!(
            "first-landing-ruleset: {} on {} lacks the rule(s) {}: the new branch is NOT protected, fix the ruleset of the repo",
            t.slug,
            t.base,
            missing.join(", ")
        )))
    }
}
