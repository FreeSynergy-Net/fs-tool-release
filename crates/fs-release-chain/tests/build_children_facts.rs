#![allow(unused_imports)]
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
//! Child runs per target (BW-3b), part 2: plan, the newest child, the merged error list and done read the facts at exactly one head.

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
fn plan_skips_green_at_the_head_and_lists_red_and_waiting() {
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    kids::child(&cx, PARENT, "unix-like", &[]).unwrap();
    let unix = format!("{PARENT}-unix-like");
    kids::child(&cx, PARENT, "windows", &depends_on(&[&unix])).unwrap();
    // nothing yet: unix-like has no result, windows waits for it
    let plan = kids::plan(&cx, PARENT, HEAD).unwrap();
    assert_eq!(plan.len(), 2);
    assert!(plan[0].starts_with("run ") && plan[1].starts_with("waiting "));
    result(&cx, &unix, HEAD, Verdict::Red);
    let plan = kids::plan(&cx, PARENT, HEAD).unwrap();
    assert!(plan[0].contains("red at this head") && plan[1].starts_with("waiting "));
    result(&cx, &unix, HEAD, Verdict::Green);
    let plan = kids::plan(&cx, PARENT, HEAD).unwrap();
    assert_eq!(plan.len(), 1);
    assert!(plan[0].starts_with("run ") && plan[0].contains("windows"));
    // green at ANOTHER head does not count
    assert_eq!(kids::plan(&cx, PARENT, OTHER).unwrap().len(), 2);
}

#[test]
fn only_the_newest_child_of_a_target_counts() {
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    kids::spawn(&cx, PARENT).unwrap();
    let win = format!("{PARENT}-windows");
    result(&cx, &win, HEAD, Verdict::Green);
    result(&cx, &format!("{PARENT}-unix-like"), HEAD, Verdict::Green);
    assert!(kids::done(&cx, PARENT, HEAD).unwrap()[0].contains("is done"));
    // a re-run exists but has no result at the head: the old green no longer completes the target
    kids::child(&cx, PARENT, "windows", &[]).unwrap();
    assert!(kids::done(&cx, PARENT, HEAD).unwrap()[0].contains("is not done"));
    assert!(kids::plan(&cx, PARENT, HEAD).unwrap()[0].contains(&format!("{win}-2")));
}

#[test]
fn errors_merge_one_entry_per_error_naming_every_target_sorted() {
    let s = Setup::new();
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    kids::spawn(&cx, PARENT).unwrap();
    let file = |name: &str, text: &str| {
        let path = s.tmp.path().join(name);
        fs::write(&path, text).unwrap();
        path
    };
    let shared_error = "[[error]]\ncrate = \"b\"\nfile = \"src/x.rs\"\nline = 3\nmessage = \"m\"\n";
    let unix = file("u.toml", &format!("{shared_error}[[error]]\ncrate = \"a\"\nfile = \"src/z.rs\"\nline = 9\nmessage = \"only unix\"\n"));
    let windows = file("w.toml", &format!("{shared_error}[[error]]\ncrate = \"b\"\nfile = \"src/x.rs\"\nline = 3\nmessage = \"n\"\n"));
    kids::result(
        &cx,
        &format!("{PARENT}-unix-like"),
        HEAD,
        Verdict::Red,
        Some(&unix),
    )
    .unwrap();
    kids::result(
        &cx,
        &format!("{PARENT}-windows"),
        HEAD,
        Verdict::Red,
        Some(&windows),
    )
    .unwrap();
    assert_eq!(
        kids::errors(&cx, PARENT, HEAD).unwrap(),
        vec![
            "a src/z.rs:9 only unix [unix-like]",
            "b src/x.rs:3 m [unix-like, windows]",
            "b src/x.rs:3 n [windows]",
            "3 errors on 2 targets",
        ]
    );
    assert_eq!(
        kids::errors(&cx, PARENT, OTHER).unwrap(),
        vec!["0 errors on 0 targets"]
    );
}

#[test]
fn done_ignores_an_optional_child() {
    let s = Setup::with(
        "[[family]]\nword = \"unix-like\"\nrequired = true\ndefault = true\n[[family]]\nword = \"web\"\nrequired = false\ndefault = true\n",
    );
    let sh = s.shared();
    let cx = ChildCx {
        shared: &sh,
        targets: &s.targets,
    };
    kids::spawn(&cx, PARENT).unwrap();
    assert!(kids::done(&cx, PARENT, HEAD).unwrap()[0].contains("is not done"));
    result(&cx, &format!("{PARENT}-unix-like"), HEAD, Verdict::Green);
    result(&cx, &format!("{PARENT}-web"), HEAD, Verdict::Red);
    assert!(kids::done(&cx, PARENT, HEAD).unwrap()[0].contains("is done"));
    let web = Target::parse("web", &s.targets).unwrap();
    assert!(!s.targets.is_required(&web));
}
