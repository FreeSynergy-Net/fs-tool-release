//! The status projection on fake facts: local remotes, the fake `gh`, a verdict table. No network, no real paths.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/status.rs"]
mod helpers;
#[path = "support/rows.rs"]
mod rows;
#[path = "support/mod.rs"]
mod support;

use std::fs;

use fs_release_chain::status::state::{Percent, StepState};
use fs_release_chain::status::steps;
use fs_release_chain::status::words::Words;
use helpers::{data, green, push_feat, state, status_of, yes};
use support::{git, run_json, World, SLUG};

#[test]
fn a_branch_that_is_not_pushed_waits_for_the_branch() {
    let w = World::new();
    let status = status_of(&w);
    assert!(matches!(state(&status, "6"), StepState::Waits(_)));
    assert_eq!(status.percent(), Percent::of(0, 5));
}

#[test]
fn green_ci_and_a_yes_row_leave_land_as_the_next_step() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    yes(&w, &head);
    let status = status_of(&w);
    for id in ["6", "8", "9"] {
        assert!(state(&status, id).is_done(), "step {id}");
    }
    assert!(matches!(state(&status, "7"), StepState::Unread(_)));
    assert!(matches!(state(&status, "10"), StepState::Waits(_)));
    assert_eq!(status.next().unwrap().id, "10");
    assert_eq!(status.percent(), Percent::of(3, 5));
    assert!(status.text().contains("[x]") && status.text().contains("60%"));
}

#[test]
fn a_run_in_progress_is_running_and_a_failed_one_is_red() {
    let w = World::new();
    let head = push_feat(&w);
    w.runs(
        SLUG,
        &run_json(
            &head,
            &[
                (1, "check", "unreviewed/feat", "in_progress", ""),
                (2, "lint", "unreviewed/feat", "completed", "success"),
            ],
        ),
    );
    assert!(matches!(state(&status_of(&w), "8"), StepState::Running(_)));
    w.runs(
        SLUG,
        &run_json(
            &head,
            &[
                (1, "check", "unreviewed/feat", "completed", "failure"),
                (2, "lint", "unreviewed/feat", "completed", "success"),
            ],
        ),
    );
    assert!(matches!(state(&status_of(&w), "8"), StepState::Red(_)));
}

#[test]
fn a_withdrawn_row_is_red_and_a_missing_file_waits() {
    let w = World::new();
    let head = push_feat(&w);
    assert!(matches!(state(&status_of(&w), "9"), StepState::Waits(_)));
    let base = rows::main_sha(&w);
    let rows = [
        rows::row("fs-demo", &head, &base, 1, "YES"),
        rows::row("fs-demo", &head, &base, 1, "NOT YET"),
    ];
    rows::write(&w, &rows);
    assert!(matches!(state(&status_of(&w), "9"), StepState::Red(_)));
}

#[test]
fn another_open_branch_on_the_same_base_is_named_as_the_reason_to_rebase() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    yes(&w, &head);
    git(
        &w.work(),
        &[
            "checkout",
            "--quiet",
            "-b",
            "unreviewed/other",
            "origin/main",
        ],
    );
    fs::write(w.work().join("other"), "x\n").unwrap();
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "other"]);
    git(
        &w.work(),
        &["push", "--quiet", "origin", "unreviewed/other"],
    );
    let other = w.head();
    let base = rows::main_sha(&w);
    let both = [
        rows::row("fs-demo", &head, &base, 1, "YES"),
        rows::row("fs-demo", &other, &base, 1, "YES"),
    ];
    rows::write(&w, &both);
    git(&w.work(), &["checkout", "--quiet", "unreviewed/feat"]);
    let status = status_of(&w);
    assert_eq!(status.siblings.len(), 1);
    let StepState::Waits(reason) = state(&status, "10") else {
        panic!("land should wait")
    };
    assert_eq!(reason.text(), "rebase after unreviewed/other lands");
    assert!(status.text().contains("same base: unreviewed/other"));
}

#[test]
fn a_landed_tagged_released_branch_is_done_through_step_11() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    yes(&w, &head);
    git(
        &w.work(),
        &["push", "--quiet", "origin", "unreviewed/feat:main"],
    );
    git(&w.work(), &["tag", "-a", "v0.0.9", "-m", "t"]);
    git(&w.work(), &["push", "--quiet", "origin", "v0.0.9"]);
    assert!(matches!(state(&status_of(&w), "11"), StepState::Running(_)));
    fs::write(
        w.fake().join("release-Org_fs-demo-v0.0.9.json"),
        "{\"isDraft\":false,\"assets\":[{\"name\":\"a\"}]}",
    )
    .unwrap();
    let status = status_of(&w);
    for id in ["10", "11"] {
        assert!(state(&status, id).is_done(), "step {id}");
    }
    // The test catalog still names v0.0.1: the line is behind the tag.
    assert!(matches!(state(&status, "12"), StepState::Waits(_)));
}

#[test]
fn the_markdown_page_ticks_what_is_done() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    let page = status_of(&w).markdown();
    assert!(
        page.contains("- [x] 8. push + CI") && page.contains("- [ ] 9. review"),
        "{page}"
    );
}

#[test]
fn the_shipped_data_files_belong_together() {
    let specs = steps::parse(&data("build-status-steps.toml")).unwrap();
    assert_eq!(specs.len(), 13);
    let words = Words::parse(&data("build-status-words.toml"), "de").unwrap();
    for spec in &specs {
        assert!(
            fs_release_chain::status::predicates::find(&spec.done_when).is_some(),
            "{}",
            spec.id
        );
        for key in [&spec.title, &spec.actor] {
            assert!(!words.fill(key, &[]).starts_with('<'), "{key}");
        }
    }
    assert!(steps::parse("step = []").is_err());
}

#[test]
fn steps_one_to_five_are_unread_and_outside_the_percent() {
    let w = World::new();
    let head = push_feat(&w);
    green(&w, &head);
    let status = status_of(&w);
    for id in ["1", "2", "3", "4", "5"] {
        assert!(
            matches!(state(&status, id), StepState::Unread(_)),
            "step {id}"
        );
    }
}

#[test]
fn a_later_not_yet_row_of_a_sibling_does_not_put_it_ahead() {
    let w = World::new();
    let head = push_feat(&w);
    git(
        &w.work(),
        &[
            "checkout",
            "--quiet",
            "-b",
            "unreviewed/other",
            "origin/main",
        ],
    );
    fs::write(w.work().join("other"), "x\n").unwrap();
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "other"]);
    git(
        &w.work(),
        &["push", "--quiet", "origin", "unreviewed/other"],
    );
    let other = w.head();
    let base = rows::main_sha(&w);
    let table = [
        rows::row("fs-demo", &other, &base, 1, "YES"),
        rows::row("fs-demo", &other, &base, 1, "NOT YET"),
        rows::row("fs-demo", &head, &base, 1, "YES"),
    ];
    rows::write(&w, &table);
    git(&w.work(), &["checkout", "--quiet", "unreviewed/feat"]);
    let status = status_of(&w);
    assert_eq!(status.siblings.len(), 1);
    assert!(!status.siblings[0].reviewed);
    let StepState::Waits(reason) = state(&status, "10") else {
        panic!("land should wait")
    };
    assert!(!reason.text().contains("rebase"));
}

#[test]
fn an_unreadable_ci_answer_waits_with_its_line_and_is_never_unread() {
    let w = World::new();
    push_feat(&w);
    w.runs(SLUG, "this is not json");
    let StepState::Waits(reason) = state(&status_of(&w), "8") else {
        panic!("ci should wait")
    };
    assert!(reason.text().contains("bad answer"), "{}", reason.text());
}
