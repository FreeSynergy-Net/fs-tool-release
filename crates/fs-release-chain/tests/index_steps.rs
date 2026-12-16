//! `index-dryrun`, `index-run`, `crate-served`: green, red, another run in flight, not a registry crate, the layer chain.

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::meta::Reach;
use fs_release_chain::Outcome;
use landing::{chain_file, ready, run, target, OURS};
use support::{run_json, World};

const ALLOW: &str = "# c\nFreeSynergy-Net/fs-demo 0.0.1 demo\n";
const LINE: &str = "demo 0.0.9 cksum ab12 -> crates/demo/demo-0.0.9.crate";
const GREEN: &str = "index-dryrun GREEN: v0.0.9 of FreeSynergy-Net/fs-demo would enter the index";

/// A registry crate whose dry run script answers `said` and whose index run enters the planned version.
fn crate_world(said: &str, code: i32) -> (World, String) {
    let (w, sha) = ready();
    fs::write(w.fake().join("allow.txt"), ALLOW).unwrap();
    fs::write(w.fake().join("index-enters"), "demo 0.0.9\n").unwrap();
    let script =
        format!("echo dryrun >> \"$FAKE_DIR/calls.log\"\ncat <<'END'\n{said}\nEND\nexit {code}\n");
    fs::write(w.root().join("rel/scripts/index-dryrun.sh"), script).unwrap();
    (w, sha)
}

fn green() -> (World, String) {
    crate_world(&format!("{LINE}\n{GREEN}"), 0)
}

fn step(w: &World, sha: &str, name: &str, reach: Reach) -> Outcome {
    w.run_target(target(w, sha, true), reach, &[name.to_string()])
}

fn done(o: &Outcome) {
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

#[test]
fn the_whole_chain_dispatches_one_index_run_and_reads_the_files() {
    let (w, sha) = green();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
    done(&o);
    assert_eq!(w.count("workflow run index.yml"), 1);
    assert_eq!(w.count("dryrun"), 1);
    // Again: the dry run is remembered and nothing is dispatched a second time.
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
    done(&o);
    assert_eq!(w.count("workflow run index.yml"), 1);
    assert_eq!(w.count("dryrun"), 1);
}

#[test]
fn a_red_dry_run_stops_before_main_moves() {
    for (said, code) in [("index-dryrun RED: the scan planned nothing", 1), (LINE, 0)] {
        let (w, sha) = crate_world(said, code);
        let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff-and-tag");
        assert!(
            matches!(&o, Outcome::Red { step, .. } if step == "index-dryrun"),
            "{}",
            o.line()
        );
        assert_ne!(support::git(&w.origin(), &["rev-parse", "main"]), sha);
    }
}

#[test]
fn a_repo_that_is_no_registry_crate_passes_all_three_with_a_note() {
    let (w, sha) = ready();
    for name in ["index-dryrun", "index-run", "crate-served"] {
        let o = step(&w, &sha, name, Reach::Public);
        done(&o);
        assert!(o.line().contains("not a registry crate"), "{}", o.line());
    }
    assert_eq!(w.count("workflow run"), 0);
}

#[test]
fn a_red_index_run_is_red() {
    let (w, sha) = green();
    fs::remove_file(w.fake().join("index-enters")).unwrap();
    fs::write(
        w.fake().join("run-500.json"),
        "{\"status\":\"completed\",\"conclusion\":\"failure\"}",
    )
    .unwrap();
    done(&step(&w, &sha, "index-dryrun", Reach::Local));
    let o = step(&w, &sha, "index-run", Reach::Public);
    assert!(matches!(o, Outcome::Red { .. }), "{}", o.line());
    assert!(o.line().contains("#500 ended failure"), "{}", o.line());
    let o = step(&w, &sha, "crate-served", Reach::Shared);
    assert!(
        o.line().contains("demo-0.0.9.crate is not in"),
        "{}",
        o.line()
    );
}

#[test]
fn another_index_run_in_flight_is_waited_for() {
    let (w, sha) = green();
    let busy = run_json(&sha, &[(9, "index", "main", "in_progress", "")]);
    w.runs_seq("FreeSynergy-Net/fs-crates", &[&busy, &busy, "[]"]);
    done(&step(&w, &sha, "index-dryrun", Reach::Local));
    done(&step(&w, &sha, "index-run", Reach::Public));
    let calls = w.calls();
    let lists = calls
        .split("workflow run index.yml")
        .next()
        .unwrap()
        .matches("run list --repo FreeSynergy-Net/fs-crates")
        .count();
    assert_eq!(lists, 3, "{calls}");
    assert_eq!(w.count("workflow run index.yml"), 1);
}

#[test]
fn a_run_that_never_ends_halts_without_a_dispatch() {
    let (w, sha) = green();
    let busy = run_json(&sha, &[(9, "index", "main", "queued", "")]);
    w.runs("FreeSynergy-Net/fs-crates", &busy);
    done(&step(&w, &sha, "index-dryrun", Reach::Local));
    let o = step(&w, &sha, "index-run", Reach::Public);
    assert!(
        matches!(&o, Outcome::Halt { reason, .. } if reason == "index-timeout"),
        "{}",
        o.line()
    );
    assert_eq!(w.count("workflow run"), 0);
}

#[test]
fn index_run_without_a_dry_run_is_red() {
    let (w, sha) = green();
    let o = step(&w, &sha, "index-run", Reach::Public);
    assert!(
        o.line().contains("run step index-dryrun first"),
        "{}",
        o.line()
    );
    assert_eq!(w.count("workflow run"), 0);
}

#[test]
fn the_layer_chain_tags_and_leaves_the_index_run_to_a_later_step() {
    let (w, sha) = green();
    let (o, _) = run(
        &w,
        target(&w, &sha, true),
        Reach::Public,
        "ff-and-tag-layer",
    );
    done(&o);
    assert_eq!(w.count("workflow run"), 0);
    assert!(chain_file("ff-and-tag-layer").is_file());
    w.runs(OURS, "[]");
    done(&step(&w, &sha, "index-run", Reach::Public));
    done(&step(&w, &sha, "crate-served", Reach::Shared));
    assert_eq!(w.count("workflow run index.yml"), 1);
}
