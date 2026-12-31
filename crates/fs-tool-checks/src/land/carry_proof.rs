//! Pattern: none (a pure decision over facts given as values; no file, no process, no network).
//!
//! The carry proof: may a rebased head land on the advisor rows of the head they read before the rebase?
//! The facts are collected elsewhere; this module only judges them. Any doubt is a refusal and the
//! ordinary row rule applies unchanged. A carry never adds a row, it only names the old rows it relies on.

use std::collections::BTreeSet;

/// The name of the check.
pub const NAME: &str = "carry-proof";

/// What is known about the rows of the earlier head (the rowed head of the same branch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowFacts {
    /// Number of different advisors whose newest row for the earlier head is a landable YES.
    pub advisors_with_landable_yes: usize,
    /// Number of different advisors the earlier head needs (1, or 2 for the security class).
    pub advisors_needed: usize,
    /// Some advisor's newest row for the earlier head is a NO.
    pub newest_row_is_no: bool,
}

/// The new head's runs and shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Landing {
    /// Every run at the new sha ended green.
    pub runs_green: bool,
    /// The new head is a plain fast-forward of main.
    pub fast_forward: bool,
}

/// What git says about the two heads' places in the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct History {
    /// The base of the earlier head is an ancestor of the base of the new head (main only moved forward).
    pub main_moved_forward: bool,
    /// The head holds `.fs/ci-patch.toml`.
    pub has_ci_patch: bool,
}

/// Everything the proof looks at, as plain values.
#[derive(Clone, Debug)]
pub struct Facts {
    /// `git patch-id --stable` of the whole diff of the earlier head (base to head), without `CHANGELOG.md`; empty when unknown.
    pub old_patch_id: String,
    /// The same for the new head.
    pub new_patch_id: String,
    /// Files the new patch touches (all commits of the range).
    pub touched_files: BTreeSet<String>,
    /// Files that changed on main between the old base and the new base.
    pub changed_on_main: BTreeSet<String>,
    /// The rows of the earlier head.
    pub rows: RowFacts,
    /// What is known about the new head's runs and shape.
    pub landing: Landing,
    /// Lines the new patch adds to the changelog, or `None` when it removes or changes a changelog line.
    pub changelog_added_lines: Option<Vec<String>>,
    /// The same for the earlier (rowed) head: the lines the advisors read.
    pub old_changelog_added_lines: Option<Vec<String>>,
    /// Main only moved forward since the earlier head.
    pub history: History,
    /// The changelog of the new head, line by line.
    pub new_changelog: Vec<String>,
    /// The changelog of main, line by line.
    pub main_changelog: Vec<String>,
}

/// Why a head is not carried. Every variant is a named line in the shadow report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotCarried {
    /// The patch of the new head is not the patch of the rowed head (or one of them is unknown).
    PatchDiffers,
    /// A file the patch touches changed on main between the two bases.
    TouchedFileChangedOnMain(String),
    /// The changelog changed on main and the patch is not add-only there.
    ChangelogOverlapNotAddOnly,
    /// The changelog lines the new head adds are not the lines the advisors read.
    ChangelogLinesDiffer,
    /// Main did not only move forward since the earlier head (its base is no ancestor of the new base).
    MainMovedBack,
    /// The patch touches a file whose change always needs fresh rows.
    NeverCarried(String),
    /// The head holds the CI patch file: it is a CI head, never a landing head.
    CiPatchHead,
    /// The earlier head lacks its landable YES rows.
    EarlierHeadNotRowed,
    /// An advisor wrote a NO after the YES.
    NewerNo,
    /// Some run at the new sha is not green.
    RunsNotGreen,
    /// The new head is not a plain fast-forward of main.
    NotFastForward,
}

/// Paths whose change is never carried: the land scripts, the carry proof itself, the security list, the guarded files (given by the caller),
/// and everything a pin round changes (workflows and actions).
#[must_use]
pub fn never_carried_reason(path: &str, guarded_files: &BTreeSet<String>) -> Option<String> {
    let prefixes = ["scripts/land/", ".github/", "actions/", ".fs/"];
    let exact = ["data/security-list.toml", "data/required-checks.toml"];
    let by_name = path.contains("carry_proof") || path.contains("carry-proof");
    if by_name
        || exact.contains(&path)
        || prefixes.iter().any(|p| path.starts_with(p))
        || guarded_files.iter().any(|entry| {
            entry == path || (entry.ends_with('/') && path.starts_with(entry.as_str()))
        })
    {
        return Some(path.to_string());
    }
    None
}

/// The changelog may overlap with main only when the patch adds lines only and the new changelog is
/// main's changelog plus exactly those lines (every main line kept, in order).
fn changelog_overlap_is_add_only(facts: &Facts) -> bool {
    let Some(added) = &facts.changelog_added_lines else {
        return false;
    };
    let mut remaining = added.iter().peekable();
    let mut main_lines = facts.main_changelog.iter().peekable();
    for line in &facts.new_changelog {
        if main_lines
            .peek()
            .is_some_and(|main_line| *main_line == line)
        {
            main_lines.next();
        } else if remaining
            .peek()
            .is_some_and(|added_line| *added_line == line)
        {
            remaining.next();
        } else {
            return false;
        }
    }
    main_lines.peek().is_none() && remaining.peek().is_none()
}

/// The decision. `Ok(())` is a carry.
///
/// # Errors
/// The first [`NotCarried`] that stops the carry; the ordinary row rule then applies.
pub fn judge(facts: &Facts, guarded_files: &BTreeSet<String>) -> Result<(), NotCarried> {
    if facts.history.has_ci_patch {
        return Err(NotCarried::CiPatchHead);
    }
    if let Some(path) = facts
        .touched_files
        .iter()
        .find_map(|path| never_carried_reason(path, guarded_files))
    {
        return Err(NotCarried::NeverCarried(path));
    }
    if facts.old_patch_id.is_empty() || facts.old_patch_id != facts.new_patch_id {
        return Err(NotCarried::PatchDiffers);
    }
    if !facts.history.main_moved_forward {
        return Err(NotCarried::MainMovedBack);
    }
    if facts.old_changelog_added_lines.is_none()
        || facts.old_changelog_added_lines != facts.changelog_added_lines
    {
        return Err(NotCarried::ChangelogLinesDiffer);
    }
    for path in facts.touched_files.intersection(&facts.changed_on_main) {
        if path == "CHANGELOG.md" && changelog_overlap_is_add_only(facts) {
            continue;
        }
        return Err(if path == "CHANGELOG.md" {
            NotCarried::ChangelogOverlapNotAddOnly
        } else {
            NotCarried::TouchedFileChangedOnMain(path.clone())
        });
    }
    if facts.rows.newest_row_is_no {
        return Err(NotCarried::NewerNo);
    }
    if facts.rows.advisors_with_landable_yes < facts.rows.advisors_needed.max(1) {
        return Err(NotCarried::EarlierHeadNotRowed);
    }
    if !facts.landing.runs_green {
        return Err(NotCarried::RunsNotGreen);
    }
    if !facts.landing.fast_forward {
        return Err(NotCarried::NotFastForward);
    }
    Ok(())
}
