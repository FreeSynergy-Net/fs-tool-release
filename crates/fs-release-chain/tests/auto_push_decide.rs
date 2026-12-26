//! `auto-push`: the decision for one head. One row where everything holds and one row for every hard stop, turned around.

use std::collections::BTreeSet;

use fs_release_chain::auto_push::{decide, Candidate, Decision, Facts, Go};

const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const NOW: i64 = 1_798_372_800;

fn go() -> Go {
    Go::parse("[[go]]\nrepo = \"fs-x\"\npush = true\nff = true\nuntil = \"2026-12-28T00:00:00Z\"\n")
        .unwrap()
}

fn candidate() -> Candidate {
    Candidate {
        repo: "fs-x".into(),
        head: HEAD.into(),
        base: Some("cccccccc".into()),
        branch: Some("c9/x".into()),
        dir: Some("/srv/work/x".into()),
        advisors: BTreeSet::from(["1".to_string(), "2".to_string()]),
        conditions: Vec::new(),
        refused_by: BTreeSet::new(),
    }
}

fn facts() -> Facts {
    Facts {
        worktree_head: Some(HEAD.into()),
        remote_main: Some("cccccccccccccccccccccccccccccccccccccccc".into()),
        is_ff: true,
        identity_ok: true,
        rows_needed: 2,
        class_note: "class security: a test".into(),
        used_today: 0,
        limit: 4,
        ci_green: true,
        ci_note: String::new(),
        now: NOW,
    }
}

fn stopped_at(c: &Candidate, f: &Facts, go: &Go) -> &'static str {
    match decide(c, f, go) {
        Decision::Stop { step, .. } => step,
        Decision::Ready => "ready",
    }
}

#[test]
fn a_head_that_passes_every_check_is_ready() {
    assert_eq!(decide(&candidate(), &facts(), &go()), Decision::Ready);
}

#[test]
fn without_a_go_in_force_nothing_is_ready() {
    assert_eq!(stopped_at(&candidate(), &facts(), &Go::default()), "go");
    let other = Go::parse("[[go]]\nrepo = \"fs-y\"\nuntil = \"2026-12-28T00:00:00Z\"\n").unwrap();
    assert_eq!(stopped_at(&candidate(), &facts(), &other), "go");
    let expired = Go::parse("[[go]]\nrepo = \"fs-x\"\nuntil = \"2026-12-27T11:00:00Z\"\n").unwrap();
    assert_eq!(stopped_at(&candidate(), &facts(), &expired), "go");
}

#[test]
fn a_condition_in_the_row_is_a_stop_for_a_person() {
    let mut c = candidate();
    c.conditions = vec!["YES to land ff once the door is released".into()];
    assert_eq!(stopped_at(&c, &facts(), &go()), "rows-found");
}

#[test]
fn too_few_rows_from_different_advisors_stop_and_enough_do_not() {
    let mut c = candidate();
    c.advisors = BTreeSet::from(["1".to_string()]);
    assert_eq!(
        stopped_at(&c, &facts(), &go()),
        "rows-found",
        "security needs two"
    );
    let mut f = facts();
    f.rows_needed = 1;
    assert_eq!(decide(&c, &f, &go()), Decision::Ready, "normal needs one");
    c.advisors.clear();
    assert_eq!(stopped_at(&c, &f, &go()), "rows-found", "never zero rows");
}

#[test]
fn the_worktree_must_be_at_exactly_the_rowed_sha() {
    let mut f = facts();
    f.worktree_head = Some("dddddddddddddddddddddddddddddddddddddddd".into());
    assert_eq!(stopped_at(&candidate(), &f, &go()), "head");
    f.worktree_head = None;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "head");
}

#[test]
fn only_a_pure_fast_forward_lands() {
    let mut f = facts();
    f.is_ff = false;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "head-ff");
    f.is_ff = true;
    f.remote_main = None;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "head-ff");
}

#[test]
fn another_identity_stops() {
    let mut f = facts();
    f.identity_ok = false;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "identity");
}

#[test]
fn a_landing_needs_two_updates_of_room_today() {
    let mut f = facts();
    f.used_today = 2;
    assert_eq!(
        decide(&candidate(), &f, &go()),
        Decision::Ready,
        "two are left"
    );
    f.used_today = 3;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "push-day-limit");
    f.used_today = 40;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "push-day-limit");
}

#[test]
fn a_head_with_a_run_that_is_not_green_does_not_land() {
    let mut f = facts();
    f.ci_green = false;
    f.ci_note = "a run is red".into();
    match decide(&candidate(), &f, &go()) {
        Decision::Stop { step, why } => {
            assert_eq!(step, "all-green");
            assert!(why.contains("a run is red"), "{why}");
        }
        Decision::Ready => panic!("a red head was ready"),
    }
}

#[test]
fn the_checks_run_in_the_order_go_rows_head_ff_identity_limit_ci() {
    let mut f = facts();
    f.is_ff = false;
    f.identity_ok = false;
    f.used_today = 9;
    f.ci_green = false;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "head-ff");
    f.is_ff = true;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "identity");
    f.identity_ok = true;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "push-day-limit");
    f.used_today = 0;
    assert_eq!(stopped_at(&candidate(), &f, &go()), "all-green");
}

#[test]
fn a_standing_refusal_of_any_advisor_stops_even_when_one_row_would_do() {
    let mut c = candidate();
    c.refused_by = BTreeSet::from(["4".to_string()]);
    let mut f = facts();
    f.rows_needed = 1;
    assert_eq!(stopped_at(&c, &f, &go()), "rows-found");
    c.refused_by.clear();
    assert_eq!(decide(&c, &f, &go()), Decision::Ready);
}

#[test]
fn a_frozen_repo_is_never_landed_by_the_machine() {
    let mut c = candidate();
    c.repo = "fs-module-movie".into();
    let go =
        Go::parse("[[go]]\nall = true\npush = true\nff = true\nuntil = \"2026-12-28T00:00:00Z\"\n")
            .unwrap();
    assert_eq!(stopped_at(&c, &facts(), &go), "frozen");
}
