//! Pattern: Specification (which repos the owner has pre-approved for the chain, and how far; a fixed list in the repo).

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::approval::Approved;
use crate::ctx::Ctx;
use crate::git;
use crate::meta::{Meta, Reach};
use crate::org_rule::{self, OrgRule};
use crate::origin::configured_slug;
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::owner::{is_release_repo, same_repo, OWNERS, RELEASE_REPO};

/// The one ref the list is read from, whatever `--base` the run targets (not settable from the command line).
pub const LIST_BRANCH: &str = "main";

/// `.fs/preapproved.toml` of the release repo, read from `origin/main` of the checkout, not from `HEAD`.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Preapproved {
    /// `Owner/name` of every repo the owner pre-approved for versions Opus has checked.
    pub repos: Vec<String>,
    /// Catalog repos `bump` and `sign` may push to (public reach only).
    #[serde(default)]
    pub catalog_targets: Vec<String>,
    /// Empty: public reach stays locked for everybody. Filled with the reference of the Opus JA that lifts the lock.
    #[serde(default)]
    pub public_ok: String,
    /// `[org-rule]`: every repo of the current organisation is admitted without an entry of its own, except the ones the rule names (security families).
    #[serde(default, rename = "org-rule")]
    pub org_rule: Option<OrgRule>,
    /// `[verdict-reach]`: the furthest reach each kind of verdict is accepted for. No line: local only.
    #[serde(default, rename = "verdict-reach")]
    pub verdict_reach: BTreeMap<String, Reach>,
}

impl Preapproved {
    /// How far a verdict of `kind` is accepted: the smaller of its data line and the `floor` of the kind in code.
    #[must_use]
    pub fn accepted_reach(&self, kind: &str, floor: Reach) -> Reach {
        self.verdict_reach
            .get(kind)
            .copied()
            .unwrap_or(Reach::Local)
            .min(floor)
    }

    /// Reads the list from `origin/main` ([`LIST_BRANCH`]) of the release repo checkout (`--release-dir`): the checkout's origin
    /// must be [`RELEASE_REPO`] of one of the two known owners ([`OWNERS`]), the ref is fetched first (when that fails, an existing ref is used below
    /// public reach, public reach is red), and the working tree, `HEAD`, any local branch and the run's `--base` count for
    /// nothing. A release of the release repo itself, or any other branch pushed to its origin, cannot bring its own list.
    ///
    /// # Errors
    /// [`Stop::Red`] when the checkout is not the release repo, the file is damaged or (public reach) the fetch failed; [`Stop::Halt`] `not-preapproved` when
    /// `origin/<base>` has no such file.
    pub fn load(ctx: &Ctx) -> Result<Preapproved, Stop> {
        let dir = &ctx.target.release_dir;
        let who = configured_slug(ctx.runner, dir).map_err(Stop::red)?;
        if !is_release_repo(&who) {
            return Err(Stop::red(format!(
                "--release-dir {} is {who}, not {RELEASE_REPO} of {}",
                dir.display(),
                OWNERS.join(" or ")
            )));
        }
        let fetched = git::fetch_raw(ctx, dir, LIST_BRANCH)?;
        if !fetched.ok() {
            if ctx.reach == Reach::Public {
                return Err(Stop::red(format!(
                    "public reach needs the fresh list (no local ref is trusted): git fetch origin {LIST_BRANCH} of {} failed ({})",
                    dir.display(),
                    fetched.first_error()
                )));
            }
            eprintln!(
                "warning: git fetch origin {LIST_BRANCH} failed, the existing refs/remotes/origin/{LIST_BRANCH} is used: {}",
                fetched.first_error()
            );
        }
        let spec = format!("refs/remotes/origin/{LIST_BRANCH}:.fs/preapproved.toml");
        let o = git::raw(ctx, dir, &["show", &spec])?;
        if !o.ok() {
            return Err(Stop::halt(
                "not-preapproved",
                format!(
                    ".fs/preapproved.toml on origin/{LIST_BRANCH} of the {RELEASE_REPO} checkout"
                ),
            ));
        }
        let list: Preapproved = toml::from_str(&o.stdout)
            .map_err(|e| Stop::red(format!(".fs/preapproved.toml: {e}")))?;
        // one fact in one place: the org rule lives in data/security-list.toml; a second copy here is refused
        if list.org_rule.is_some() {
            return Err(Stop::red(
                ".fs/preapproved.toml still has an [org-rule] table: the org rule is read from data/security-list.toml only (one list, one place)",
            ));
        }
        let rule = crate::security_list::org_rule(ctx, dir)?;
        let mut list = list;
        list.org_rule = rule;
        Ok(list)
    }

    /// How the repo is admitted: `explicit entry` (on the list), `org rule`, or `None`. The word goes into the log line of the landing.
    #[must_use]
    pub fn admitted_by(&self, slug: &str) -> Option<&'static str> {
        if self.repos.iter().any(|r| same_repo(r, slug)) {
            Some("explicit entry")
        } else if self.org_rule.as_ref().is_some_and(|r| r.covers(slug)) {
            Some("org rule")
        } else {
            None
        }
    }

    /// [`Self::allows`] and, when the repo is admitted by the org rule and the run reaches beyond this machine, the facts of the rule (owner, fork, archived,
    /// id as recorded at the first landing); the way of admission goes into the log line (`admitted-by=`), also for an explicit entry.
    ///
    /// # Errors
    /// What [`Self::allows`] says, `org-rule-facts` or `org-rule-repo`.
    pub fn admit(
        &self,
        ctx: &Ctx,
        slug: &str,
        catalog_slug: &str,
        reach: Reach,
    ) -> Result<(), Stop> {
        self.allows(slug, catalog_slug, reach)?;
        if reach == Reach::Local {
            return Ok(());
        }
        let how = self.admitted_by(slug).unwrap_or("explicit entry");
        if how == "org rule" {
            let f = org_rule::facts(ctx, slug)?;
            org_rule::admit(&org_rule::record_path(&ctx.target.release_dir), slug, &f)?;
        }
        let line = format!("admitted-by={how} repo={slug}");
        eprintln!("{line}");
        ctx.audit.borrow_mut().push(line);
        Ok(())
    }

    /// A run that touches more than this machine needs the repo on the list (the same repo under either known owner counts, any other owner never); public reach also needs the lifted lock and
    /// the catalog repo among the catalog targets.
    ///
    /// # Errors
    /// [`Stop::Halt`] `not-preapproved`, `public-locked` or `catalog-not-preapproved`.
    pub fn allows(&self, slug: &str, catalog_slug: &str, reach: Reach) -> Result<(), Stop> {
        if reach == Reach::Local {
            return Ok(());
        }
        if self.admitted_by(slug).is_none() {
            return Err(Stop::halt(
                "not-preapproved",
                format!("{slug} on the list in .fs/preapproved.toml (on origin of {RELEASE_REPO})"),
            ));
        }
        if reach == Reach::Public && self.public_ok.trim().is_empty() {
            return Err(Stop::halt(
                "public-locked",
                "the Opus JA entry (`public_ok`) in .fs/preapproved.toml: public reach is locked",
            ));
        }
        if reach == Reach::Public
            && !self
                .catalog_targets
                .iter()
                .any(|r| same_repo(r, catalog_slug))
        {
            return Err(Stop::halt(
                "catalog-not-preapproved",
                format!("{catalog_slug} in `catalog_targets` of .fs/preapproved.toml"),
            ));
        }
        Ok(())
    }
}

/// The kind of verdict must be accepted as far as the command reaches: the one comparison, on values, no kind is named
/// here. Without a list (a run that stays on this machine) every kind is accepted for local only.
///
/// # Errors
/// [`Stop::Halt`] `verdict-reach`.
pub fn require_verdict_reach(
    list: Option<&Preapproved>,
    a: &Approved,
    meta: &Meta,
) -> Result<(), Stop> {
    let accepted = list.map_or(Reach::Local, |l| l.accepted_reach(&a.kind, a.floor));
    if meta.reach <= accepted {
        return Ok(());
    }
    Err(Stop::halt(
        "verdict-reach",
        format!(
            "a verdict accepted for {} ({}): `{}` is accepted for {} only",
            meta.reach.word(),
            meta.name,
            a.kind,
            accepted.word()
        ),
    ))
}
