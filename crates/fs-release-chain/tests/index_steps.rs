//! `index-dryrun`, `index-run`, `crate-served`: green, red, another run in flight, not a registry crate, the layer chain.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::meta::Reach;
use fs_tool_sys::outcome::Outcome;
use landing::{chain_file, ready, run, target, OURS};
use support::{git, run_json, World};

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

/// A head of a repo with NO allow line whose workspace member publishes to the registry (inherited from the workspace).
fn publishing_without_a_line() -> (World, String) {
    let (w, _) = ready();
    let work = w.work();
    fs::write(
        work.join("Cargo.toml"),
        "[workspace]\nmembers = [\"m\"]\n[workspace.package]\nversion = \"0.0.9\"\npublish = [\"freesynergy\"]\n",
    )
    .unwrap();
    fs::create_dir_all(work.join("m")).unwrap();
    fs::write(
        work.join("m/Cargo.toml"),
        "[package]\nname = \"demo\"\nversion.workspace = true\npublish.workspace = true\n",
    )
    .unwrap();
    support::git(&work, &["add", "."]);
    support::git(&work, &["commit", "--quiet", "-m", "publish"]);
    let sha = w.head();
    // The working tree says otherwise; only the head counts.
    fs::write(work.join("m/Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    (w, sha)
}

#[test]
fn a_publishing_repo_without_an_allow_line_is_red() {
    let (w, sha) = publishing_without_a_line();
    let o = step(&w, &sha, "index-dryrun", Reach::Local);
    assert!(matches!(o, Outcome::Red { .. }), "{}", o.line());
    assert!(o.line().contains("allow line missing"), "{}", o.line());
}

#[test]
fn step_tag_alone_needs_the_green_dry_run_of_a_registry_crate() {
    let (w, sha) = green();
    w.approve(&sha, "JA");
    support::git(&w.work(), &["push", "--quiet", "origin", "HEAD:main"]);
    let o = step(&w, &sha, "tag", Reach::Public);
    assert!(
        o.line().contains("run step index-dryrun first"),
        "{}",
        o.line()
    );
    assert_eq!(support::git(&w.origin(), &["tag", "-l"]), "");
    done(&step(&w, &sha, "index-dryrun", Reach::Local));
    done(&step(&w, &sha, "tag", Reach::Public));
    assert_eq!(support::git(&w.origin(), &["tag", "-l"]), "v0.0.9");
}

#[test]
fn a_cancelled_own_run_is_dispatched_again() {
    let (w, sha) = green();
    fs::write(
        w.fake().join("run-500.first"),
        "{\"status\":\"completed\",\"conclusion\":\"cancelled\"}",
    )
    .unwrap();
    // The first dispatch enters nothing; the second one does.
    let enters = w.fake().join("index-enters");
    fs::rename(&enters, w.fake().join("index-enters.later")).unwrap();
    done(&step(&w, &sha, "index-dryrun", Reach::Local));
    let o = step(&w, &sha, "index-run", Reach::Public);
    done(&o);
    assert_eq!(w.count("workflow run index.yml"), 2);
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
    // The index run still needs the push CI of main at the tagged commit (green here).
    done(&step(&w, &sha, "index-run", Reach::Public));
    done(&step(&w, &sha, "crate-served", Reach::Shared));
    assert_eq!(w.count("workflow run index.yml"), 1);
}

#[test]
fn the_index_run_and_the_tag_wait_for_the_push_ci_of_main_at_the_tagged_commit() {
    let (w, sha) = green();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    done(&o);
    // main moved to the commit, but its push CI has not started: neither step goes on.
    let rows = [(1, "check", "unreviewed/feat", "completed", "success")];
    w.runs(OURS, &run_json(&sha, &rows));
    let o = step(&w, &sha, "index-run", Reach::Public);
    assert!(
        o.line().starts_with("HALT index-run ci-missing"),
        "{}",
        o.line()
    );
    assert_eq!(w.count("workflow run"), 0);
    let o = step(&w, &sha, "tag", Reach::Public);
    assert!(o.line().starts_with("HALT tag ci-missing"), "{}", o.line());
    // A red push CI on main is red, never a tag.
    let rows = [(11, "check", "main", "completed", "failure")];
    w.runs(OURS, &run_json(&sha, &rows));
    let o = step(&w, &sha, "tag", Reach::Public);
    assert!(o.line().starts_with("RED tag"), "{}", o.line());
}

#[test]
fn a_commit_below_the_moved_on_base_branch_can_be_tagged_but_a_foreign_one_cannot() {
    let (w, sha) = green();
    let (o, _) = run(&w, target(&w, &sha, true), Reach::Public, "ff");
    done(&o);
    // Somebody lands the next commit on main before the tag is set (two releases in a row).
    let other = w.root().join("other");
    let origin = w.origin();
    git(
        &w.root(),
        &["clone", "--quiet", origin.to_str().unwrap(), "other"],
    );
    fs::write(other.join("next.txt"), "next\n").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "--quiet", "-m", "next"]);
    git(&other, &["push", "--quiet", "origin", "HEAD:main"]);
    let o = step(&w, &sha, "tag", Reach::Public);
    assert!(
        !o.line().contains("run merge-ff first"),
        "an ancestor of main is on main: {}",
        o.line()
    );
    // A commit that is not below main is not tagged.
    git(&other, &["checkout", "--quiet", "-b", "side", &sha]);
    fs::write(other.join("side.txt"), "side\n").unwrap();
    git(&other, &["add", "."]);
    git(&other, &["commit", "--quiet", "-m", "side"]);
    let side = git(&other, &["rev-parse", "HEAD"]);
    git(
        &other,
        &["push", "--quiet", "origin", "HEAD:refs/heads/side"],
    );
    git(&w.work(), &["fetch", "--quiet", "origin", "side"]);
    git(&w.work(), &["reset", "--quiet", "--hard", &side]);
    w.approve(&side, "JA");
    let o = step(&w, &side, "tag", Reach::Public);
    assert!(o.line().contains("is not below it"), "{}", o.line());
}
