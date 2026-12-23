#![allow(unused_imports)]
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
//! Child runs per target (BW-3b), part 3: BW-3 records still load, the schedule names equal the Task names, `status` counts targets.

#[path = "support/children.rs"]
mod children_support;
#[path = "support/status.rs"]
mod helpers;
#[path = "support/rows.rs"]
mod rows;
#[path = "support/mod.rs"]
mod support;

use std::fs;

use children_support::*;
use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::meta::Reach;
use fs_release_chain::runs::children as kids;
use fs_release_chain::runs::{
    Budget, ChildCx, DataTargets, DimensionWord, KindSet, RunId, RunKind, RunRecord, RunStore,
    RunView, Target, TargetSource, Verdict,
};
use fs_release_chain::status::facts::Facts;
use fs_release_chain::status::state::StepState;
use fs_release_chain::status::words::Words;
use fs_release_chain::status::{steps, Status};
use helpers::{data, state};
use support::{World, SLUG};
#[test]
fn a_bw3_record_without_the_new_parts_loads_and_the_task_names_are_kept() {
    let old = "id = \"fs-demo-feat\"\nkind = \"build\"\nrepo = \"Org/fs-demo\"\nbranch = \"feat\"\nstarted = 1\n[notes]\nneed = \"n\"\n";
    let rec: RunRecord = toml::from_str(old).unwrap();
    assert!(rec.parent().is_none() && rec.depends_on().is_empty() && rec.budget().is_none());
    // a drift check: the schedule keys of a full record are the Task field names of the data file
    let s = Setup::new();
    let kind = RunKind::parse("build", &KindSet::from_words(["build"])).unwrap();
    let parent = RunRecord::new(
        RunId::parse("p").unwrap(),
        kind.clone(),
        SLUG,
        "feat",
        None,
        1,
    );
    let dep = RunId::parse("p-a").unwrap();
    let target = s.targets.find("windows").unwrap();
    let mut full = RunRecord::child(
        &parent,
        kind,
        RunId::parse("p-b").unwrap(),
        target,
        1,
        vec![dep],
        2,
    );
    let money = DimensionWord::parse("money-eur", &s.rules).unwrap();
    full.set_schedule(
        Some(fs_release_chain::runs::Moment::from_epoch(10)),
        Some(fs_release_chain::runs::Moment::from_epoch(20)),
        Some(Budget::new(250, money)),
    );
    let table: toml::Table = toml::from_str(&toml::to_string(&full).unwrap()).unwrap();
    for name in s.rules.task_field_names() {
        assert!(
            table.contains_key(name),
            "the record has no `{name}` like the Task field"
        );
    }
    assert_eq!(s.rules.task_field_names().len(), 4);
    assert_eq!(
        table["budget"]
            .as_table()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["amount", "dimension"]
    );
    assert_eq!(
        toml::from_str::<RunRecord>(&toml::to_string(&full).unwrap()).unwrap(),
        full
    );
}

#[test]
fn status_counts_the_targets_green_at_the_head_and_a_run_without_children_stays_unread() {
    let w = World::new();
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    let head = helpers::push_feat(&w);
    fs::create_dir_all(s.tmp.path().join("data")).unwrap();
    fs::write(s.tmp.path().join("data/runs.toml"), data("runs.toml")).unwrap();
    let view = |s: &Setup| {
        RunView::read(
            s.tmp.path(),
            Some(&s.tmp.path().join("runs")),
            SLUG,
            "unreviewed/feat",
        )
        .unwrap()
        .unwrap()
    };
    assert!(view(&s).targets_green(&head).is_none());
    kids::spawn(&cx, PARENT).unwrap();
    result(&cx, &format!("{PARENT}-windows"), &head, Verdict::Green);
    assert_eq!(view(&s).targets_green(&head), Some((1, 2)));
    let at_step_7 = |s: &Setup| state(&status_with(&w, Some(view(s))), "7");
    let StepState::Waits(why) = at_step_7(&s) else {
        panic!("waits")
    };
    assert_eq!(why.text(), "1 of 2 targets green at this head");
    result(&cx, &format!("{PARENT}-unix-like"), &head, Verdict::Green);
    assert_eq!(view(&s).targets_green(&head), Some((2, 2)));
    assert!(at_step_7(&s).is_done());
    assert_eq!(view(&s).targets_green(OTHER), Some((0, 2)));
    // a branch without a run keeps the card
    assert!(matches!(
        state(&status_with(&w, None), "7"),
        StepState::Unread(_)
    ));
}

fn status_with(w: &World, run: Option<RunView>) -> Status {
    let specs = steps::parse(&data("build-status-steps.toml")).unwrap();
    let words = Words::parse(&data("build-status-words.toml"), "en").unwrap();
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
    Status::project(SLUG, "feat", &specs, &facts, &words).unwrap()
}
