#![allow(unused_imports)]
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
//! Child runs per target (BW-3b), part 1: bad input is refused, a cycle is refused, spawn is idempotent, a re-run is a new child.
//! Temp directories under the scratch tree, never /tmp.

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
fn bad_input_is_refused() {
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    assert_eq!(
        key(kids::child(&cx, PARENT, "amiga", &[])),
        Err("err.target")
    );
    assert_eq!(
        key(kids::child(&cx, PARENT, "web", &[])),
        Err("err.target-not-applicable")
    );
    assert_eq!(
        key(kids::child(
            &cx,
            PARENT,
            "windows",
            &depends_on(&["nothing"])
        )),
        Err("err.depends-unknown")
    );
    assert_eq!(
        key(kids::child(&cx, "nothing", "windows", &[])),
        Err("err.no-run")
    );
    assert_eq!(
        key(DimensionWord::parse("furlongs", &s.rules)),
        Err("err.dimension")
    );
    assert_eq!(
        key(kids::result(&cx, PARENT, HEAD, Verdict::Green, None)),
        Err("err.not-child")
    );
    assert_eq!(
        key(kids::result(&cx, PARENT, "XYZ", Verdict::Green, None)),
        Err("err.not-child")
    );
    kids::child(&cx, PARENT, "windows", &[]).unwrap();
    assert_eq!(
        key(kids::result(
            &cx,
            "fs-demo-unreviewed-feat-windows",
            "XYZ",
            Verdict::Green,
            None
        )),
        Err("err.head")
    );
    assert_eq!(
        key(kids::child(
            &cx,
            "fs-demo-unreviewed-feat-windows",
            "windows",
            &[]
        )),
        Err("err.not-parent")
    );
}

#[test]
fn a_cycle_is_refused() {
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    kids::spawn(&cx, PARENT).unwrap();
    // a hand-edited record: unix-like waits for windows; then windows would wait for unix-like
    let windows_id = RunId::parse("fs-demo-unreviewed-feat-windows").unwrap();
    let unix = s
        .store
        .load(&RunId::parse("fs-demo-unreviewed-feat-unix-like").unwrap())
        .unwrap()
        .unwrap();
    let parent = s
        .store
        .load(&RunId::parse(PARENT).unwrap())
        .unwrap()
        .unwrap();
    let edited = RunRecord::child(
        &parent,
        unix.kind().clone(),
        unix.id().clone(),
        unix.target().unwrap().clone(),
        1,
        vec![windows_id.clone()],
        1,
    );
    s.store.save(&edited).unwrap();
    let unix = edited;
    let windows = s.store.load(&windows_id).unwrap().unwrap();
    let all = s.store.all().unwrap();
    let siblings: Vec<RunRecord> = all.into_iter().filter(|r| r.parent().is_some()).collect();
    let unix_id = unix.id().clone();
    assert_eq!(
        key(fs_release_chain::runs::children::check_depends(
            windows.id(),
            &[unix_id],
            &siblings
        )),
        Err("err.depends-cycle")
    );
    assert_eq!(
        key(fs_release_chain::runs::children::check_depends(
            windows.id(),
            &[windows.id().clone()],
            &siblings
        )),
        Err("err.depends-cycle")
    );
}

#[test]
fn spawn_is_idempotent_and_a_rerun_is_a_new_child() {
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    assert_eq!(kids::spawn(&cx, PARENT).unwrap().len(), 2);
    assert_eq!(
        kids::spawn(&cx, PARENT).unwrap(),
        vec!["fs-demo-unreviewed-feat: no child is missing"]
    );
    assert_eq!(s.store.all().unwrap().len(), 3);
    // the parent is still "the run of the branch"
    assert_eq!(
        s.store
            .find(SLUG, "unreviewed/feat")
            .unwrap()
            .unwrap()
            .id()
            .as_str(),
        PARENT
    );
    let win = format!("{PARENT}-windows");
    assert_eq!(
        key(kids::child(&cx, PARENT, "windows", &[])),
        Err("err.child-open")
    );
    result(&cx, &win, HEAD, Verdict::Red);
    kids::child(&cx, PARENT, "windows", &[]).unwrap();
    assert_eq!(s.store.all().unwrap().len(), 4);
    assert!(s
        .store
        .load(&RunId::parse(&format!("{win}-2")).unwrap())
        .unwrap()
        .is_some());
}
