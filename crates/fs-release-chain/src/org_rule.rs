//! Pattern: Specification (the ONE rule that admits every repo of our organisation to the release chain without an entry of its own, and what it never covers).
//!
//! Security boundary (advisor decision of 22.12.2026, floors F1-F5): the rule covers a repo only when its owner is exactly [`crate::owner::CURRENT_ORG`]
//! (no case folding, no old owner), its name is on neither exclusion list (family prefixes and names of the security repos: they stay on the explicit list),
//! and the repo itself is what the first landing saw: the numeric id from the API is recorded at the first landing and must match from then on; a fork or an
//! archived repo is never covered. The lists and the rule change only in a commit whose `changed_by` names two advisors. The rule relaxes nothing else:
//! advisor rows, green CI at exactly the head, the audit log and the lock stay as they are.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::ctx::Ctx;
use crate::gh::gh;
use crate::outcome::Stop;
use crate::owner::CURRENT_ORG;
use crate::slug;

/// The `[org-rule]` table of `data/security-list.toml` (its `changed_by` is the one of the file's top level).
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct OrgRule {
    /// Names of repos the rule never covers (they need an explicit entry).
    #[serde(default)]
    pub except_names: Vec<String>,
    /// Name prefixes the rule never covers (a new repo of a security family is never admitted by the rule).
    #[serde(default)]
    pub except_prefixes: Vec<String>,
    /// The reference of the decision, naming at least two different advisors (`Advisor<N>`); the tool refuses a rule without it. This is only a text check: the real floor is that `.fs/preapproved.toml` lands only with two advisor rows.
    #[serde(default)]
    pub changed_by: String,
}

/// True when `text` names at least two different advisors (`Advisor<digits>`): the reference shape of every change of a closed list.
#[must_use]
pub fn names_two_advisors(text: &str) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for (i, _) in text.match_indices("Advisor") {
        let rest = &text[i + "Advisor".len()..];
        let n = rest.chars().take_while(char::is_ascii_digit).count();
        if n > 0 && !seen.contains(&&rest[..n]) {
            seen.push(&rest[..n]);
        }
    }
    seen.len() >= 2
}

impl OrgRule {
    /// The shape of the rule itself.
    ///
    /// # Errors
    /// The reference does not name two advisors.
    pub fn validate(&self) -> Result<(), String> {
        if names_two_advisors(&self.changed_by) {
            Ok(())
        } else {
            Err("[org-rule] `changed_by` must name two different advisors (Advisor<N>+Advisor<M> ...)".into())
        }
    }

    /// Does the rule cover this slug? Owner exact, a valid slug, and not on an exclusion list.
    #[must_use]
    pub fn covers(&self, s: &str) -> bool {
        if slug::validate(s).is_err() || s.split_once('/').map(|(o, _)| o) != Some(CURRENT_ORG) {
            return false;
        }
        // GitHub names are case-insensitive: a new `FS-Kernel-x` is the kernel family too
        let name = slug::name(s).to_ascii_lowercase();
        !self
            .except_names
            .iter()
            .any(|n| n.to_ascii_lowercase() == name)
            && !self
                .except_prefixes
                .iter()
                .any(|p| name.starts_with(&p.to_ascii_lowercase()))
    }
}

/// What the API says about a repo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoFacts {
    pub id: u64,
    pub archived: bool,
    pub fork: bool,
    pub owner: String,
}

impl RepoFacts {
    /// Parses the line `<id> <archived> <fork> <owner>` that the query prints.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let mut it = line.split_whitespace();
        let id = it.next()?.parse().ok()?;
        let flag = |w: Option<&str>| match w? {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        };
        let archived = flag(it.next())?;
        let fork = flag(it.next())?;
        let owner = it.next()?.to_string();
        it.next().is_none().then_some(Self {
            id,
            archived,
            fork,
            owner,
        })
    }
}

/// The facts of a repo from the API.
///
/// # Errors
/// [`Stop::Halt`] `org-rule-facts` when the API does not answer; the rule never admits a repo it could not look at.
pub fn facts(ctx: &Ctx, s: &str) -> Result<RepoFacts, Stop> {
    let o = gh(
        ctx,
        &[
            "api",
            &format!("repos/{s}"),
            "--jq",
            "[.id,.archived,.fork,.owner.login]|map(tostring)|join(\" \")",
        ],
    )?;
    RepoFacts::parse(o.stdout.trim())
        .filter(|_| o.ok())
        .ok_or_else(|| {
            Stop::halt(
                "org-rule-facts",
                format!(
                    "the API facts of {s} (id, archived, fork, owner): {}",
                    o.first_error()
                ),
            )
        })
}

/// Where the ids of the repos admitted by the rule are kept: outside every worktree, in the git folder of ONE release checkout (a fresh checkout records anew; moving the record into tracked audit data is a card).
#[must_use]
pub fn record_path(release_dir: &Path) -> PathBuf {
    release_dir
        .join(".git")
        .join("fs-release-chain")
        .join("org-rule-ids.tsv")
}

fn read_record(path: &Path) -> BTreeMap<String, u64> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (slug, id) = l.split_once('\t')?;
            Some((slug.to_string(), id.trim().parse().ok()?))
        })
        .collect()
}

/// F1: owner exact, no fork, not archived, and the id equals the one recorded at the first admission (recorded now when there is none).
///
/// # Errors
/// [`Stop::Halt`] `org-rule-repo` with the reason; [`Stop::Red`] when the record cannot be written.
pub fn admit(record: &Path, s: &str, f: &RepoFacts) -> Result<(), Stop> {
    let bad = |why: &str| {
        Err(Stop::halt("org-rule-repo", format!("{s}: {why} (the org rule covers only a live, original repo of {CURRENT_ORG} whose id never changed)")))
    };
    if f.owner != CURRENT_ORG {
        return bad(&format!("the API says owner {}", f.owner));
    }
    if f.fork {
        return bad("it is a fork");
    }
    if f.archived {
        return bad("it is archived");
    }
    let mut ids = read_record(record);
    match ids.get(s) {
        Some(id) if *id != f.id => {
            return bad(&format!(
                "id {} differs from {id} recorded at the first landing",
                f.id
            ))
        }
        Some(_) => return Ok(()),
        None => {}
    }
    ids.insert(s.to_string(), f.id);
    if let Some(dir) = record.parent() {
        fs::create_dir_all(dir).map_err(|e| Stop::red(format!("{}: {e}", dir.display())))?;
    }
    let text = ids.iter().fold(String::new(), |t, (k, v)| {
        t + k + "\t" + &v.to_string() + "\n"
    });
    fs::write(record, text).map_err(|e| Stop::red(format!("{}: {e}", record.display())))
}
