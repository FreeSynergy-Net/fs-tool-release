//! The run object (BW-3): start refuses duplicates and non-build kinds, notes need the profile's words, the status reads the
//! notes of a run, the observer lists what belongs to no run. Temp directories from `tempfile` like the other tests of the crate.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/status.rs"]
mod helpers;
#[path = "support/rows.rs"]
mod rows;
#[path = "support/mod.rs"]
mod support;

use std::fs;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::observer::{findings, Finding, OldStock, Sighting};
use fs_release_chain::runs::actions::{self, Given, Shared};
use fs_release_chain::runs::{
    FileRunStore, KindSet, RunId, RunKind, RunRecord, RunRules, RunStore, RunView, WhatIsIt,
};
use fs_release_chain::runs::{KindOf, ObjectKind, UsedBy};
use fs_release_chain::status::facts::Facts;
use fs_release_chain::status::state::StepState;
use fs_release_chain::status::words::Words;
use fs_release_chain::status::{steps, Status};
use helpers::{data, state, status_of};
use support::{World, SLUG};

struct Setup {
    tmp: tempfile::TempDir,
    rules: RunRules,
    words: Words,
}

impl Setup {
    fn new() -> Setup {
        let tmp = tempfile::tempdir().unwrap();
        let wf = tmp.path().join("workflows");
        fs::create_dir_all(&wf).unwrap();
        for name in ["build.toml", "build-module.toml", "review.yaml"] {
            fs::write(wf.join(name), "x: 1\n").unwrap();
        }
        Setup {
            rules: RunRules::parse(&data("runs.toml")).unwrap(),
            words: Words::parse(&data("build-status-words.toml"), "en").unwrap(),
            tmp,
        }
    }

    fn store(&self) -> FileRunStore {
        FileRunStore::new(self.tmp.path().join("runs"))
    }
}

fn shared<'a>(s: &'a Setup, store: &'a FileRunStore) -> Shared<'a> {
    Shared {
        rules: &s.rules,
        store,
        words: &s.words,
        release_dir: s.tmp.path(),
    }
}

fn start(sh: &Shared, kind: &str) -> Result<Vec<String>, String> {
    actions::start(sh, kind, SLUG, "unreviewed/feat", Some("BW-3")).map_err(|e| e.key().to_string())
}

#[test]
fn start_prints_one_line_and_refuses_a_duplicate_and_a_non_build_kind() {
    let s = Setup::new();
    let store = s.store();
    let sh = shared(&s, &store);
    let lines = start(&sh, "build-module").unwrap();
    assert_eq!(
        lines,
        vec!["run fs-demo-unreviewed-feat build-module Org/fs-demo unreviewed/feat"]
    );
    assert_eq!(start(&sh, "build"), Err("err.duplicate".to_string()));
    assert_eq!(
        actions::start(&sh, "review", SLUG, "unreviewed/other", None).map_err(|e| e.key()),
        Err("err.kind")
    );
    assert_eq!(store.all().unwrap().len(), 1);
}

#[test]
fn notes_take_only_the_words_of_the_profile_and_the_line_needs_its_parts() {
    let s = Setup::new();
    let store = s.store();
    let sh = shared(&s, &store);
    start(&sh, "build").unwrap();
    let id = "fs-demo-unreviewed-feat";
    let nobody: Vec<String> = vec![];
    let note = |word: &str, value: Option<&str>| {
        let given = Given {
            value,
            object_kind: None,
            used_by: &nobody,
            single_user_reason: None,
            kind_of: None,
        };
        actions::note(&sh, id, word, &given).map_err(|e| e.key())
    };
    assert!(note("need", Some("a run object")).is_ok());
    assert_eq!(note("colour", Some("x")), Err("err.note-word"));
    assert_eq!(note("plan", None), Err("err.note-empty"));
    assert_eq!(note("what-is-it", None), Err("err.parts"));
    let one = vec!["a".to_string()];
    let given = Given {
        value: None,
        object_kind: Some("object"),
        used_by: &one,
        single_user_reason: None,
        kind_of: Some("run"),
    };
    assert_eq!(
        actions::note(&sh, id, "what-is-it", &given).map_err(|e| e.key()),
        Err("err.users-few")
    );
    let reason = Given {
        single_user_reason: Some("first of its sort"),
        ..given
    };
    assert!(actions::note(&sh, id, "what-is-it", &reason).is_ok());
}

fn record(notes: &[(&str, &str)], line: Option<(&[&str], Option<&str>)>) -> RunView {
    let rules = RunRules::parse(&data("runs.toml")).unwrap();
    let kind = RunKind::parse("build", &KindSet::from_words(["build"])).unwrap();
    let mut rec = RunRecord::new(
        RunId::of(SLUG, "feat").unwrap(),
        kind,
        SLUG,
        "feat",
        None,
        1,
    );
    for (word, value) in notes {
        rec.set_note(word, value, &rules).unwrap();
    }
    if let Some((users, reason)) = line {
        let users: Vec<String> = users.iter().map(|u| (*u).to_string()).collect();
        let r = &rules.what_is_it;
        rec.set_what_is_it(WhatIsIt::new(
            ObjectKind::parse("object", r).unwrap(),
            UsedBy::parse(&users, reason, r).unwrap(),
            KindOf::parse("run").unwrap(),
        ));
    }
    RunView::new(rec, rules)
}

fn status_with(w: &World, run: Option<RunView>) -> Status {
    let base = status_of(w);
    let specs = steps::parse(&data("build-status-steps.toml")).unwrap();
    let runner = w.runner();
    let ctx = Ctx::new(
        w.target(),
        Reach::Local,
        Timing::standard(),
        &runner,
        &w.clock,
    );
    let mut facts = Facts::read(&ctx).unwrap();
    facts.run = run;
    Status::project(SLUG, "feat", &specs, &facts, base.words()).unwrap()
}

#[test]
fn a_run_with_all_five_notes_shows_steps_one_to_five_done() {
    let w = World::new();
    let notes = [
        ("need", "n"),
        ("stock", "s"),
        ("extends", "extends run"),
        ("plan", "p"),
        ("wiki", "none"),
    ];
    let status = status_with(&w, Some(record(&notes, Some((&["a", "b"], None)))));
    for id in ["1", "2", "3", "4", "5"] {
        assert!(state(&status, id).is_done(), "step {id}");
    }
}

#[test]
fn the_extend_step_is_red_without_the_line_or_with_one_user_and_a_branch_without_a_run_is_unread() {
    let w = World::new();
    let notes = [("extends", "extends run")];
    let red = |s: &Status| matches!(state(s, "3"), StepState::Red(_));
    assert!(red(&status_with(&w, Some(record(&notes, None)))));
    let one_with_reason = status_with(
        &w,
        Some(record(&notes, Some((&["a"], Some("first of its sort"))))),
    );
    assert!(state(&one_with_reason, "3").is_done());
    assert!(matches!(
        state(&status_with(&w, Some(record(&[], None))), "3"),
        StepState::Waits(_)
    ));
    assert!(matches!(
        state(&status_with(&w, None), "3"),
        StepState::Unread(_)
    ));
}

#[test]
fn the_observer_lists_a_branch_and_a_row_without_a_run_and_spares_old_stock_and_landed_heads() {
    let rec = record(&[], None).record().clone();
    let heads = vec![
        ("a".repeat(40), "unreviewed/feat".to_string()),
        ("b".repeat(40), "unreviewed/lonely".to_string()),
        ("c".repeat(40), "unreviewed/old".to_string()),
    ];
    let old = OldStock::parse("[old.fs-demo]\nbranches = [\"unreviewed/old\"]\n").unwrap();
    let row = |sha: &str| {
        let text = format!("| fs-demo bw3 | {sha} | YES | x |");
        fs_release_chain::approval::rows::Row::parse(&text).unwrap()
    };
    let rows = vec![
        row(&"a".repeat(40)),
        row(&"d".repeat(40)),
        row(&"e".repeat(40)),
    ];
    let landed = |h: &str| h.starts_with('e');
    // the run is for the repo slug + branch `feat`; give it the branch the heads name
    let run = RunRecord::new(
        rec.id().clone(),
        rec.kind().clone(),
        SLUG,
        "unreviewed/feat",
        None,
        1,
    );
    let found = findings(&Sighting {
        repo: SLUG,
        runs: &[run],
        heads: &heads,
        rows: &rows,
        old: &old,
        landed: &landed,
    });
    assert_eq!(
        found,
        vec![
            Finding::Branch("unreviewed/lonely".into()),
            Finding::Row("dddddddd".into(), "fs-demo bw3".into()),
        ]
    );
}

#[test]
fn the_run_kinds_of_the_real_workflow_folder_are_the_build_flows() {
    // the real folder, not a fake one: a flow file moves from YAML to TOML and its kind must stay
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../workflows");
    let kinds = KindSet::read(&dir, "build").unwrap();
    assert_eq!(
        kinds.listing(),
        "build, build-library, build-module, build-program"
    );
}
