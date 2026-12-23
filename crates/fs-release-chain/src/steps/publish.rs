//! Pattern: Strategy, part of the chain commands (the three commands that move refs on the remote: push, merge-ff, tag).

use crate::git::{self, short};
use crate::meta::{Meta, Reach, Risk};
use crate::steps::{Frame, Step};
use fs_tool_sys::outcome::{Note, StepResult, Stop};

/// The branch a bundle is pushed to: `unreviewed/bundle-<repo>-<yyyy-mm-dd>` (`repo` without its owner).
#[must_use]
pub fn bundle_branch(slug: &str, date: &str) -> String {
    let repo = slug.rsplit('/').next().unwrap_or(slug);
    format!("unreviewed/bundle-{repo}-{date}")
}

/// Today's date in UTC as `yyyy-mm-dd` (days since 1970 turned into a civil date).
fn today_utc() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400);
    let z = i64::try_from(days).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Pushes the branch (never forced: a rejected push is red).
pub struct Push;

impl Step for Push {
    fn meta(&self) -> Meta {
        Meta {
            name: "push",
            risk: Risk::Publish,
            reach: Reach::Public,
            preview: "{{branch}} is pushed to {{remote}}.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        let t = &f.ctx.target;
        // Only `unreviewed/**` pushes run the whole land set (picture, platform, security) and only their runs count as landing evidence (PLAN 91b).
        if !t.branch.starts_with("unreviewed/") {
            return Err(Stop::red(format!(
                "{} is not a branch of unreviewed/**: only those runs count for a landing; a bundle goes to {}",
                t.branch,
                bundle_branch(&t.slug, &today_utc())
            )));
        }
        if git::remote_branch(f.ctx, &t.repo_dir, &t.branch)?.as_deref() == Some(f.head) {
            return Ok(Note::text(format!(
                "{} is at {} on the remote already",
                t.branch,
                short(f.head)
            )));
        }
        let spec = format!("{}:refs/heads/{}", f.head, t.branch);
        let o = git::raw(f.ctx, &t.repo_dir, &["push", "origin", &spec])?;
        if o.ok() {
            Ok(Note::text(format!(
                "pushed {} at {}",
                t.branch,
                short(f.head)
            )))
        } else {
            Err(Stop::red(format!("push rejected: {}", o.first_error())))
        }
    }
}

/// Moves the base branch forward to exactly the checked commit, without a merge commit. Asks GitHub for the CI result
/// itself; the run log is not believed.
pub struct MergeFf;

impl Step for MergeFf {
    fn meta(&self) -> Meta {
        Meta {
            name: "merge-ff",
            risk: Risk::Publish,
            reach: Reach::Public,
            preview: "{{base}} is moved forward to {{sha}} without a merge commit.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        let t = &f.ctx.target;
        // Same rule as `all-green`: no profile means the standard rule, skipped/neutral/cancelled are never green.
        super::all_green::judge_head(f, None, false, crate::green::Gate::Land)?;
        // The full run (CI relief CR-2): a head whose profile asks it never lands without it.
        super::full_run::require(f)?;
        // a frozen module repo takes no pin, rename or value switch (the conversion itself lands)
        super::frozen_guard::require(f)?;
        let Some(base) = git::remote_branch(f.ctx, &t.repo_dir, &t.base)? else {
            return Err(Stop::red(format!(
                "{} does not exist on the remote",
                t.base
            )));
        };
        if base == f.head {
            return Ok(Note::text(format!(
                "{} is at {} already",
                t.base,
                short(f.head)
            )));
        }
        git::fetch(f.ctx, &t.repo_dir, &t.base)?;
        if !git::is_ancestor(f.ctx, &t.repo_dir, &base, f.head)? {
            return Err(Stop::red(format!(
                "{} moved to {}: rebase needed (new CI, new approval)",
                t.base,
                short(&base)
            )));
        }
        let spec = format!("{}:refs/heads/{}", f.head, t.base);
        let o = git::raw(f.ctx, &t.repo_dir, &["push", "origin", &spec])?;
        if o.ok() {
            Ok(Note::text(format!("{} moved to {}", t.base, short(f.head))))
        } else {
            Err(Stop::red(format!("merge-ff rejected: {}", o.first_error())))
        }
    }
}

/// Sets the release tag on the base branch head and pushes it. A tag is never moved.
pub struct Tag;

impl Step for Tag {
    fn meta(&self) -> Meta {
        Meta {
            name: "tag",
            risk: Risk::Publish,
            reach: Reach::Public,
            preview: "The tag {{tag}} is set on {{sha}} and pushed.",
            undo: "none",
        }
    }

    fn run(&self, f: &Frame) -> StepResult {
        let t = &f.ctx.target;
        let tag = t.tag();
        let name = format!("tags/{tag}");
        if let Some(at) = git::remote_ref(f.ctx, &t.repo_dir, &name)? {
            return if at == f.head {
                Ok(Note::text(format!("{tag} is on {} already", short(f.head))))
            } else {
                Err(Stop::red(format!(
                    "tag {tag} exists on {}, not on {}",
                    short(&at),
                    short(f.head)
                )))
            };
        }
        // The commit is on the base branch: at its head, or below it when the base moved on (two releases in a row).
        let base_head = git::remote_branch(f.ctx, &t.repo_dir, &t.base)?;
        if base_head.as_deref() != Some(f.head) {
            git::fetch(f.ctx, &t.repo_dir, &t.base)?;
            let below = base_head.is_some()
                && git::is_ancestor(f.ctx, &t.repo_dir, f.head, &format!("origin/{}", t.base))?;
            if !below {
                return Err(Stop::red(format!(
                    "{} is not at {} and {} is not below it: run merge-ff first",
                    t.base,
                    short(f.head),
                    short(f.head)
                )));
            }
        }
        // Never tag a commit whose push CI on the base branch is not finished and green (no run yet is a halt).
        super::all_green::judge_head(f, Some(&t.base), false, crate::green::Gate::Tag)?;
        // The first tag of a repo is never set on a guess, whatever way the step is started (also `step tag` alone).
        super::first_tag::check(f)?;
        super::package_probe::check(f)?;
        super::index_dryrun::require(f)?;
        match git::rev(f.ctx, &t.repo_dir, &format!("refs/tags/{tag}^{{commit}}")) {
            Ok(local) if local != f.head => {
                return Err(Stop::red(format!(
                    "local tag {tag} is on {}, not on {}",
                    short(&local),
                    short(f.head)
                )));
            }
            Ok(_) => {}
            Err(_) => {
                git::out(f.ctx, &t.repo_dir, &["tag", "-a", &tag, f.head, "-m", &tag])?;
            }
        }
        let o = git::raw(
            f.ctx,
            &t.repo_dir,
            &["push", "origin", &format!("refs/tags/{tag}")],
        )?;
        if o.ok() {
            Ok(Note::text(format!("tag {tag} pushed on {}", short(f.head))))
        } else {
            Err(Stop::red(format!("tag push rejected: {}", o.first_error())))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundle_branch_has_repo_without_owner_and_the_date() {
        assert_eq!(
            bundle_branch("FreeSynergy-Net/fs-tool-release", "2026-12-23"),
            "unreviewed/bundle-fs-tool-release-2026-12-23"
        );
    }

    #[test]
    fn the_date_is_a_civil_date() {
        let d = today_utc();
        assert_eq!(d.len(), 10, "{d}");
        assert!(d.starts_with("20"), "{d}");
    }
}
