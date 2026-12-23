//! Test of the kind `advisor-rows-unproven`: which row approves a head, what takes it away, and that every commit of
//! `main..head` is covered or acknowledged.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/rows.rs"]
mod rows;
mod support;

use rows::{commit, judge, main_sha, refusal, row, write};
use support::{git, World};

const YES: &str = "YES to land ff, no tag, on fully green CI at exactly this head";

/// A world whose branch has two commits on main: (world, base, first, head).
fn two() -> (World, String, String, String) {
    let w = World::new();
    let base = main_sha(&w);
    let first = w.head();
    let head = commit(&w, "second");
    (w, base, first, head)
}

#[test]
fn a_yes_row_of_this_repo_for_exactly_this_head_approves() {
    let (w, base, _, head) = two();
    write(&w, &[row("fs-demo", &head, &base, 2, YES)]);
    let a = judge(&w, None, &[]).unwrap();
    assert_eq!(a.proof.approved, head);
    assert!(a.statement.is_some());
    assert!(judge(&w, Some("merge-ff"), &[]).is_ok());
    write(
        &w,
        &[row("fs-demo", &head, &base, 2, &format!("**{YES}**"))],
    );
    assert!(judge(&w, None, &[]).is_ok());
}

#[test]
fn another_repo_another_head_or_another_word_does_not() {
    let (w, base, first, head) = two();
    for r in [
        row("fs-demo-two", &head, &base, 2, YES),
        row("fs-other", &head, &base, 2, YES),
        row("fs-demo", &first, &base, 1, YES),
        row("fs-demo", &head[..12], &base, 2, YES),
        row("fs-demo", &head, &base, 2, "CONTENT YES; land later"),
        row("fs-demo", &head, &base, 2, "3d view: YES"),
        row(
            "fs-demo",
            &head,
            &base,
            2,
            "NOT YET, one MUST. YES after it",
        ),
        row(
            "fs-demo",
            &head,
            &base,
            2,
            &format!("YES for the rest; NO for {}", &head[..8]),
        ),
    ] {
        write(&w, std::slice::from_ref(&r));
        let line = refusal(judge(&w, None, &[]));
        assert!(line.starts_with("halt review"), "{r}: {line}");
    }
    write(&w, &[]);
    assert!(refusal(judge(&w, None, &[])).starts_with("halt review "));
}

#[test]
fn a_later_row_takes_the_approval_away_and_a_still_later_yes_gives_it_back() {
    let (w, base, _, head) = two();
    let yes = row("fs-demo", &head, &base, 2, YES);
    for no in [
        "NOT YET: my YES row above is withdrawn",
        "**NOT YET**, one MUST",
        "NO (NOT YET: M1)",
        "WITHDRAWN",
        "CONTENT YES, NOT to land",
    ] {
        let later = row("fs-demo", &head, &base, 2, no);
        write(&w, &[yes.clone(), later.clone()]);
        let line = refusal(judge(&w, None, &[]));
        assert!(line.starts_with("halt review-no"), "{no}: {line}");
        write(&w, &[later, yes.clone()]);
        assert!(judge(&w, None, &[]).is_ok(), "{no}");
    }
    // A short sha and a broken table row withdraw too.
    let short = format!("| CORRECTION | {} (on x) | NOT YET |\n", &head[..8]);
    let shifted = format!("| fs-demo a|b | {head} (x) | NOT YET | r |\n");
    for no in [short, shifted] {
        write(&w, &[yes.clone(), no.clone()]);
        assert!(
            refusal(judge(&w, None, &[])).starts_with("halt review-no"),
            "{no}"
        );
    }
    // A later row for a commit on top, which only names this head as its base, takes nothing away.
    let above = row("fs-demo", &"a".repeat(40), &head, 1, "NOT YET");
    write(&w, &[yes, above]);
    assert!(judge(&w, None, &[]).is_ok());
}

#[test]
fn every_commit_needs_a_row_and_the_uncovered_ones_are_named() {
    let (w, base, first, head) = two();
    let tail = row("fs-demo", &head, &first, 1, YES);
    write(&w, std::slice::from_ref(&tail));
    let line = refusal(judge(&w, None, &[]));
    assert!(line.starts_with("approval-uncovered: 1 "), "{line}");
    assert!(line.contains(&first[..7]), "{line}");
    write(&w, &[row("fs-demo", &first, &base, 1, YES), tail.clone()]);
    assert!(judge(&w, None, &[]).is_ok());
    // The earlier row is withdrawn afterwards, or belongs to another repo: its commit is open again.
    write(
        &w,
        &[
            row("fs-demo", &first, &base, 1, YES),
            tail.clone(),
            row("fs-demo", &first, &base, 1, "NOT YET: M1"),
        ],
    );
    assert!(refusal(judge(&w, None, &[])).starts_with("approval-uncovered"));
    write(&w, &[row("fs-other", &first, &base, 1, YES), tail]);
    assert!(refusal(judge(&w, None, &[])).starts_with("approval-uncovered"));
}

#[test]
fn a_range_whose_count_git_does_not_confirm_covers_only_its_head() {
    let (w, base, first, head) = two();
    for r in [
        row("fs-demo", &head, &base, 3, YES),
        row("fs-demo", &head, &base, 1, YES),
        row("fs-demo", &head, &"b".repeat(40), 2, YES),
        format!("| fs-demo | {head} (unreviewed/x; on {base}) | {YES} | r |\n"),
    ] {
        write(&w, std::slice::from_ref(&r));
        let line = refusal(judge(&w, None, &[]));
        assert!(line.contains(&first[..7]), "{r}: {line}");
        assert!(!line.contains(&head[..7]), "{r}: {line}");
    }
    // The shapes of the real rows that carry a range.
    for cell in [
        format!("{head} (unreviewed/x; 2 commits on {}: a b)", &base[..10]),
        format!("{head} (b; 2 commits on main {base})"),
        format!("`{head}` (b; 2 commits on {} = main: a b)", &base[..8]),
    ] {
        write(&w, &[format!("| fs-demo | {cell} | {YES} | r |\n")]);
        assert!(judge(&w, None, &[]).is_ok(), "{cell}");
    }
}

#[test]
fn an_acknowledged_commit_passes_with_its_reason_on_record() {
    let (w, _, first, head) = two();
    write(&w, &[row("fs-demo", &head, &first, 1, YES)]);
    let ack = format!("{}=version only", &first[..8]);
    let a = judge(&w, None, &[&ack]).unwrap();
    let want = format!("{}=version_only", &first[..7]);
    assert_eq!(a.proof.acknowledged.as_deref(), Some(want.as_str()));
    assert!(a.record().contains(&("ack", want.as_str())));
    // Another commit's acknowledgement covers nothing.
    let line = refusal(judge(&w, None, &["0000000=other"]));
    assert!(line.starts_with("approval-uncovered"), "{line}");
    // It never stands in for the YES of the head.
    write(&w, &[]);
    let both = format!("{}=trust me", &head[..8]);
    assert!(refusal(judge(&w, None, &[&ack, &both])).starts_with("halt review"));
}

#[test]
fn a_marked_commit_cannot_be_acknowledged() {
    let w = World::new();
    let marked = commit(&w, "DEV-ONLY, must not\n\ndo not\nland");
    let head = commit(&w, "top");
    let base = main_sha(&w);
    let first = git(&w.work(), &["rev-parse", "HEAD~2"]);
    write(
        &w,
        &[
            row("fs-demo", &first, &base, 1, YES),
            row("fs-demo", &head, &marked, 1, YES),
        ],
    );
    let ack = format!("{}=fine", &marked[..8]);
    let line = refusal(judge(&w, None, &[&ack]));
    assert!(line.starts_with("approval-marked"), "{line}");
}

#[test]
fn an_ack_needs_a_sha_and_a_reason_and_cannot_write_another_record_key() {
    use fs_release_chain::approval::Ack;
    for bad in [
        "",
        "abc1234",
        "abc1234=",
        "abc1234=  ",
        "abc=why",
        "zzzzzzz=why",
    ] {
        assert!(Ack::parse(bad).is_err(), "{bad}");
    }
    let line = Ack::parse("abc1234=x proof=runner")
        .unwrap()
        .line("abc1234ff");
    assert_eq!(line, "abc1234=x_proof-runner");
}

#[test]
fn the_tag_and_what_follows_it_need_a_row_that_grants_exactly_this_tag() {
    let (w, base, _, head) = two();
    for verdict in [
        "YES to land ff and YES to TAG v0.0.9 at exactly this head, after a green dry run",
        "YES to land ff and TAG v0.0.9 at exactly H by CI",
        "YES to land ff + TAG v0.0.9 on green CI",
        "YES to TAG v0.0.9 at this same commit",
        "YES to land ff on fully green CI (check, windows; running) and TAG v0.0.9 at exactly it",
        "YES to land ff after part E; YES to TAG v0.0.9 at the version commit",
        "YES to land ff and TAG v0.0.9 (red = v0.0.10, no tag move)",
    ] {
        write(&w, &[row("fs-demo", &head, &base, 2, verdict)]);
        for command in ["tag", "index-run"] {
            let r = judge(&w, Some(command), &[]);
            assert!(r.is_ok(), "{verdict}: {r:?}");
        }
    }
    for verdict in [
        YES,
        "YES to land ff",
        "YES to land ff, NO TAG yet, on green CI",
        "YES to land ff on green CI. TAG v0.0.9 NOT YET: M1",
        "YES to land ff and TAG v0.0.9 is not covered",
        "YES to land ff. The first TAG v0.0.9 row above is about the tag",
        "YES to land ff; the gates of my row. M1 and TAG v0.0.9 come next",
        "YES to land ff, the v0.0.9 TAG waits for M1",
        "YES to land ff and TAG v0.0.10",
        "YES to land ff and TAG v0.0.9.1",
        "YES to land ff and TAG v0.0.8",
        "YES to tag",
    ] {
        write(&w, &[row("fs-demo", &head, &base, 2, verdict)]);
        let line = refusal(judge(&w, Some("tag"), &[]));
        assert!(line.starts_with("tag-not-granted"), "{verdict}: {line}");
        for command in ["merge-ff", "first-landing"] {
            assert!(
                judge(&w, Some(command), &[]).is_ok(),
                "{command}: {verdict}"
            );
        }
    }
    // The LAST row decides: a later land-only row takes the grant back.
    let grant = row("fs-demo", &head, &base, 2, "YES to land ff and TAG v0.0.9");
    write(&w, &[grant, row("fs-demo", &head, &base, 2, YES)]);
    assert!(refusal(judge(&w, Some("tag"), &[])).starts_with("tag-not-granted"));
}

#[test]
fn coverage_is_judged_against_main_of_the_remote_and_a_missing_file_halts() {
    let (w, _, first, head) = two();
    // main moves on the remote to the first commit: only the second one is left to cover.
    write(&w, &[row("fs-demo", &head, &first, 1, YES)]);
    git(
        &w.work(),
        &["push", "--quiet", "origin", &format!("{first}:main")],
    );
    assert!(judge(&w, None, &[]).is_ok());
    std::fs::remove_file(w.root().join("verdict.md")).unwrap();
    assert!(refusal(judge(&w, None, &[])).starts_with("halt review "));
}
