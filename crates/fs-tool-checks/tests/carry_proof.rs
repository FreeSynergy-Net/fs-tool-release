//! The carry proof: a rebased head lands on the old rows only when every fact holds; each refusal is named.

use std::collections::BTreeSet;

use fs_tool_checks::land::carry_proof::{judge, Facts, History, Landing, NotCarried, RowFacts};

fn set(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

fn lines(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

/// A head that is a clean rebase: same patch, nothing shared with main, two landable rows, green, fast-forward.
fn clean() -> Facts {
    Facts {
        old_patch_id: "aaaa".into(),
        new_patch_id: "aaaa".into(),
        touched_files: set(&["crates/x/src/a.rs"]),
        changed_on_main: set(&["crates/y/src/b.rs"]),
        rows: RowFacts {
            advisors_with_landable_yes: 2,
            advisors_needed: 2,
            newest_row_is_no: false,
        },
        landing: Landing {
            runs_green: true,
            fast_forward: true,
        },
        changelog_added_lines: Some(Vec::new()),
        old_changelog_added_lines: Some(Vec::new()),
        history: History {
            main_moved_forward: true,
            has_ci_patch: false,
        },
        new_changelog: Vec::new(),
        main_changelog: Vec::new(),
    }
}

fn no_guarded() -> BTreeSet<String> {
    BTreeSet::new()
}

#[test]
fn a_clean_rebase_is_carried() {
    assert_eq!(judge(&clean(), &no_guarded()), Ok(()));
}

#[test]
fn a_changed_patch_is_refused_and_an_unknown_patch_too() {
    let mut facts = clean();
    facts.new_patch_id = "bbbb".into();
    assert_eq!(judge(&facts, &no_guarded()), Err(NotCarried::PatchDiffers));
    let mut unknown = clean();
    unknown.old_patch_id = String::new();
    unknown.new_patch_id = String::new();
    assert_eq!(
        judge(&unknown, &no_guarded()),
        Err(NotCarried::PatchDiffers)
    );
}

#[test]
fn a_touched_file_that_changed_on_main_is_refused() {
    let mut facts = clean();
    facts.changed_on_main = set(&["crates/x/src/a.rs"]);
    assert_eq!(
        judge(&facts, &no_guarded()),
        Err(NotCarried::TouchedFileChangedOnMain(
            "crates/x/src/a.rs".into()
        ))
    );
}

#[test]
fn a_changelog_overlap_passes_only_when_it_is_add_only() {
    let mut facts = clean();
    facts.touched_files = set(&["CHANGELOG.md"]);
    facts.changed_on_main = set(&["CHANGELOG.md"]);
    facts.main_changelog = lines(&["m1", "m2"]);
    facts.changelog_added_lines = Some(lines(&["mine"]));
    facts.old_changelog_added_lines = Some(lines(&["mine"]));
    facts.new_changelog = lines(&["m1", "mine", "m2"]);
    assert_eq!(judge(&facts, &no_guarded()), Ok(()));
    facts.new_changelog = lines(&["m1", "mine"]); // a main line dropped
    assert_eq!(
        judge(&facts, &no_guarded()),
        Err(NotCarried::ChangelogOverlapNotAddOnly)
    );
    facts.new_changelog = lines(&["m1", "mine", "m2", "extra"]); // a line the patch did not add
    assert_eq!(
        judge(&facts, &no_guarded()),
        Err(NotCarried::ChangelogOverlapNotAddOnly)
    );
    facts.new_changelog = lines(&["m2", "mine", "m1"]); // main lines out of order
    assert_eq!(
        judge(&facts, &no_guarded()),
        Err(NotCarried::ChangelogOverlapNotAddOnly)
    );
    facts.changelog_added_lines = None; // the patch changes or removes a changelog line
    facts.new_changelog = lines(&["m1", "mine", "m2"]);
    assert_eq!(
        judge(&facts, &no_guarded()),
        Err(NotCarried::ChangelogLinesDiffer)
    );
}

#[test]
fn the_never_carried_files_are_refused() {
    for path in [
        "scripts/land/land.sh",
        ".fs/release.toml",
        ".fs/preapproved.toml",
        ".github/workflows/lint.yml",
        "actions/x/action.yml",
        "data/security-list.toml",
        "crates/fs-release-chain/src/carry_proof.rs",
    ] {
        let mut facts = clean();
        facts.touched_files = set(&[path]);
        assert_eq!(
            judge(&facts, &no_guarded()),
            Err(NotCarried::NeverCarried(path.into())),
            "{path}"
        );
    }
    let mut guarded = clean();
    guarded.touched_files = set(&["data/crate-sources.toml"]);
    assert_eq!(
        judge(&guarded, &set(&["data/crate-sources.toml"])),
        Err(NotCarried::NeverCarried("data/crate-sources.toml".into()))
    );
}

#[test]
fn a_ci_patch_head_is_never_carried() {
    let mut facts = clean();
    facts.history.has_ci_patch = true;
    assert_eq!(judge(&facts, &no_guarded()), Err(NotCarried::CiPatchHead));
}

#[test]
fn rows_runs_and_fast_forward_are_all_needed() {
    let mut no = clean();
    no.rows.newest_row_is_no = true;
    assert_eq!(judge(&no, &no_guarded()), Err(NotCarried::NewerNo));
    let mut one_row = clean();
    one_row.rows.advisors_with_landable_yes = 1;
    assert_eq!(
        judge(&one_row, &no_guarded()),
        Err(NotCarried::EarlierHeadNotRowed)
    );
    let mut none = clean();
    none.rows = RowFacts {
        advisors_with_landable_yes: 0,
        advisors_needed: 0,
        newest_row_is_no: false,
    };
    assert_eq!(
        judge(&none, &no_guarded()),
        Err(NotCarried::EarlierHeadNotRowed)
    );
    let mut red = clean();
    red.landing.runs_green = false;
    assert_eq!(judge(&red, &no_guarded()), Err(NotCarried::RunsNotGreen));
    let mut behind = clean();
    behind.landing.fast_forward = false;
    assert_eq!(
        judge(&behind, &no_guarded()),
        Err(NotCarried::NotFastForward)
    );
}

#[test]
fn changelog_lines_that_differ_from_the_ones_the_advisors_read_are_refused_even_without_a_main_change(
) {
    let mut changed = clean();
    changed.changelog_added_lines = Some(lines(&["a different line"]));
    changed.old_changelog_added_lines = Some(lines(&["the line read"]));
    assert_eq!(
        judge(&changed, &no_guarded()),
        Err(NotCarried::ChangelogLinesDiffer)
    );
    let mut edited = clean();
    edited.changelog_added_lines = None;
    assert_eq!(
        judge(&edited, &no_guarded()),
        Err(NotCarried::ChangelogLinesDiffer)
    );
    let mut unknown = clean();
    unknown.old_changelog_added_lines = None;
    assert_eq!(
        judge(&unknown, &no_guarded()),
        Err(NotCarried::ChangelogLinesDiffer)
    );
}

#[test]
fn a_guarded_folder_entry_matches_every_file_below_it() {
    let mut facts = clean();
    facts.touched_files = set(&["withdrawn/record.toml"]);
    assert_eq!(
        judge(&facts, &set(&["withdrawn/"])),
        Err(NotCarried::NeverCarried("withdrawn/record.toml".into()))
    );
    assert_eq!(
        judge(&facts, &set(&["withdrawn"])),
        Ok(()),
        "an entry without the slash is a file name"
    );
}

#[test]
fn a_main_that_moved_back_is_refused() {
    let mut facts = clean();
    facts.history.main_moved_forward = false;
    assert_eq!(judge(&facts, &no_guarded()), Err(NotCarried::MainMovedBack));
}
