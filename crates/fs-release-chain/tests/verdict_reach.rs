//! Test of `[verdict-reach]`: how far a kind of verdict is accepted is data from `origin/main`, capped by the floor in code.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_release_chain::meta::Reach;
use fs_release_chain::preapproved::Preapproved;
use fs_tool_sys::outcome::Outcome;
use support::flow::{all_green, stopped_at};
use support::{git, World};

const HEAD: &str =
    "repos = [\"Org/fs-demo\"]\ncatalog_targets = [\"Org/fs-catalog\"]\npublic_ok = \"ok\"\n";

fn ready() -> World {
    let w = World::new();
    let sha = w.head();
    w.approve(&sha, "JA");
    all_green(&w, &sha);
    w
}

/// Writes the list with this tail into the release checkout and commits it; on its origin only when `push` is set.
fn list(w: &World, tail: &str, push: bool) {
    let rel = w.root().join("rel");
    fs::write(rel.join(".fs/preapproved.toml"), format!("{HEAD}{tail}")).unwrap();
    git(&rel, &["commit", "--quiet", "--allow-empty", "-am", "list"]);
    if push {
        git(&rel, &["push", "--quiet", "origin", "main"]);
    }
}

fn push_step(w: &World) -> Outcome {
    w.run_names(Reach::Public, &["push".to_string()])
}

fn remote_has_branch(w: &World) -> bool {
    !git(&w.origin(), &["branch", "--list", "unreviewed/feat"]).is_empty()
}

fn assert_halted(w: &World, o: &Outcome) {
    assert_eq!(stopped_at(o), "halt push verdict-reach", "{}", o.line());
    assert!(!remote_has_branch(w), "nothing was pushed");
    assert!(
        !w.root().join("audit/AUDIT.log").exists(),
        "nothing started"
    );
}

#[test]
fn a_kind_without_a_line_reaches_local_only() {
    for tail in [
        "",
        "[verdict-reach]\n",
        "[verdict-reach]\nother = \"public\"\n",
    ] {
        let w = ready();
        list(&w, tail, true);
        assert_halted(&w, &push_step(&w));
        let o = w.run_names(Reach::Public, &["approval".to_string()]);
        assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    }
}

#[test]
fn a_command_above_the_data_line_halts_and_one_within_it_runs() {
    let w = ready();
    list(&w, "[verdict-reach]\nrunner = \"shared\"\n", true);
    assert_halted(&w, &push_step(&w));
    list(&w, "[verdict-reach]\nrunner = \"public\"\n", true);
    let o = push_step(&w);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(remote_has_branch(&w));
}

#[test]
fn the_data_line_is_cut_to_the_floor_and_never_raised_to_it() {
    let text = format!("{HEAD}[verdict-reach]\nwide = \"public\"\nnarrow = \"local\"\n");
    let p: Preapproved = toml::from_str(&text).unwrap();
    assert_eq!(p.accepted_reach("wide", Reach::Shared), Reach::Shared);
    assert_eq!(p.accepted_reach("wide", Reach::Public), Reach::Public);
    assert_eq!(p.accepted_reach("narrow", Reach::Public), Reach::Local);
    assert_eq!(p.accepted_reach("absent", Reach::Public), Reach::Local);
}

#[test]
fn the_table_is_read_from_origin_main_not_from_the_checkout() {
    let w = ready();
    list(&w, "", true);
    // Widened only locally: committed but not pushed, then also changed in the working tree.
    list(&w, "[verdict-reach]\nrunner = \"public\"\n", false);
    assert_halted(&w, &push_step(&w));
    fs::write(
        w.root().join("rel/.fs/preapproved.toml"),
        format!("{HEAD}[verdict-reach]\nrunner = \"public\"\n# again\n"),
    )
    .unwrap();
    assert_halted(&w, &push_step(&w));
}

#[test]
fn a_reach_word_nobody_knows_is_red() {
    let w = ready();
    list(&w, "[verdict-reach]\nrunner = \"everywhere\"\n", true);
    let o = push_step(&w);
    assert_eq!(stopped_at(&o), "red preflight", "{}", o.line());
}

#[test]
fn the_shipped_list_has_its_three_lines() {
    let p: Preapproved = toml::from_str(include_str!("../../../.fs/preapproved.toml")).unwrap();
    let lines: Vec<(&str, Reach)> = p
        .verdict_reach
        .iter()
        .map(|(k, r)| (k.as_str(), *r))
        .collect();
    assert_eq!(
        lines,
        [
            ("advisor-rows-unproven", Reach::Public),
            ("runner", Reach::Public),
            ("session-unproven", Reach::Shared)
        ]
    );
}
