//! The facts of a rebase are read from a real git repository; the proof then carries a clean rebase and refuses the others.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use fs_tool_checks::land::carry_facts::{collect, exists, Known};
use fs_tool_checks::land::carry_proof::{judge, NotCarried, RowFacts};

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git starts");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn write(repo: &Path, name: &str, text: &str) {
    fs::write(repo.join(name), text).expect("file written");
}

fn commit(repo: &Path, message: &str) -> String {
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", message]);
    git(repo, &["rev-parse", "HEAD"])
}

fn fresh(name: &str) -> PathBuf {
    let repo = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(&repo).expect("folder");
    git(&repo, &["init", "-q", "-b", "main"]);
    write(&repo, "a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n9\n");
    write(&repo, "CHANGELOG.md", "# C\nm1\n");
    commit(&repo, "base");
    repo
}

fn known() -> Known {
    Known {
        rows: RowFacts {
            advisors_with_landable_yes: 1,
            advisors_needed: 1,
            newest_row_is_no: false,
        },
        new_runs_green: true,
    }
}

/// A branch with one patch (b.txt, a line of a.txt and a changelog line), rebased over a main that moved.
fn rebased(name: &str, main_touches: &str) -> (PathBuf, String, String) {
    let repo = fresh(name);
    git(&repo, &["checkout", "-q", "-b", "feat"]);
    write(&repo, "b.txt", "b\n");
    write(&repo, "a.txt", "one\n2\n3\n4\n5\n6\n7\n8\n9\n");
    write(&repo, "CHANGELOG.md", "# C\nmine\nm1\n");
    let old = commit(&repo, "feat");
    git(&repo, &["checkout", "-q", "main"]);
    if main_touches == "a.txt" {
        write(&repo, "a.txt", "1\n2\n3\n4\n5\n6\n7\n8\nnine\n");
    } else {
        write(&repo, main_touches, "moved\n");
    }
    write(&repo, "CHANGELOG.md", "# C\nm2\nm1\n");
    commit(&repo, "main moves");
    git(&repo, &["checkout", "-q", "-b", "feat2", &old]);
    let rebase = Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args([
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.org",
            "rebase",
            "-q",
            "main",
        ])
        .output()
        .expect("rebase starts");
    if !rebase.status.success() {
        // the changelog conflicts in this fixture: keep both sides, the way the owner does
        write(&repo, "CHANGELOG.md", "# C\nmine\nm2\nm1\n");
        git(&repo, &["add", "-A"]);
        let status = Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.org",
                "-c",
                "core.editor=true",
                "rebase",
                "--continue",
            ])
            .status()
            .expect("continue");
        assert!(status.success());
    }
    let new = git(&repo, &["rev-parse", "HEAD"]);
    (repo, old, new)
}

#[test]
fn a_clean_rebase_with_an_add_only_changelog_overlap_is_carried() {
    let (repo, old, new) = rebased("carry-facts-clean", "c.txt");
    let facts = collect(&repo, &old, &new, "main", &known()).expect("facts");
    assert_eq!(judge(&facts, &BTreeSet::default()), Ok(()), "{facts:?}");
}

#[test]
fn a_rebase_over_a_change_of_a_touched_file_is_refused() {
    let (repo, old, new) = rebased("carry-facts-overlap", "a.txt");
    let facts = collect(&repo, &old, &new, "main", &known()).expect("facts");
    assert_eq!(
        judge(&facts, &BTreeSet::default()),
        Err(NotCarried::TouchedFileChangedOnMain("a.txt".into()))
    );
}

#[test]
fn a_changed_patch_is_refused() {
    let (repo, old, _) = rebased("carry-facts-changed", "c.txt");
    git(&repo, &["checkout", "-q", "feat2"]);
    write(&repo, "d.txt", "one more\n");
    let new = commit(&repo, "one more file");
    let facts = collect(&repo, &old, &new, "main", &known()).expect("facts");
    assert_eq!(
        judge(&facts, &BTreeSet::default()),
        Err(NotCarried::PatchDiffers)
    );
}

#[test]
fn a_git_failure_is_a_refusal_and_never_an_absent_file() {
    let (repo, old, new) = rebased("carry-facts-git-error", "c.txt");
    // a revision that does not exist: every read of it fails
    let missing = "0123456789012345678901234567890123456789";
    assert!(collect(&repo, &old, missing, "main", &known()).is_err());
    assert!(collect(&repo, missing, &new, "main", &known()).is_err());
    assert!(collect(&repo, &old, &new, "no-such-branch", &known()).is_err());
}

#[test]
fn a_repo_without_a_changelog_or_a_ci_patch_has_neither() {
    let repo = fresh("carry-facts-no-changelog");
    git(&repo, &["rm", "-q", "CHANGELOG.md"]);
    let base = commit(&repo, "no changelog");
    git(&repo, &["checkout", "-q", "-b", "feat"]);
    write(&repo, "b.txt", "b\n");
    let head = commit(&repo, "feat");
    let facts = collect(&repo, &head, &head, "main", &known()).expect("facts");
    assert!(!facts.history.has_ci_patch);
    assert!(facts.new_changelog.is_empty() && facts.main_changelog.is_empty());
    let _ = base;
}

#[test]
fn the_probe_of_a_file_refuses_when_git_cannot_answer_and_tells_absent_from_present() {
    let repo = fresh("carry-facts-exists");
    assert_eq!(exists(&repo, "main", "a.txt"), Ok(true));
    assert_eq!(exists(&repo, "main", "no-such-file.txt"), Ok(false));
    assert!(exists(&repo, "no-such-revision", "a.txt").is_err());
    let not_a_repo = repo.join("a.txt");
    assert!(exists(&not_a_repo, "main", "a.txt").is_err());
}

#[test]
fn a_head_that_changes_only_the_changelog_has_its_own_patch_value() {
    let repo = fresh("carry-facts-changelog-only");
    git(&repo, &["checkout", "-q", "-b", "feat"]);
    write(&repo, "CHANGELOG.md", "# C\nmine\nm1\n");
    let head = commit(&repo, "changelog only");
    let facts = collect(&repo, &head, &head, "main", &known()).expect("facts");
    assert_eq!(facts.old_patch_id, facts.new_patch_id);
    assert_ne!(facts.old_patch_id, "");
}
