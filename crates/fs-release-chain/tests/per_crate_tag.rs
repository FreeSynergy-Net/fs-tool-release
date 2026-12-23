//! Pattern: Arrange-Act-Assert (kit rows of the per-crate release: the tag is `<crate>-v<version>`, and the step `version` reads THAT crate's manifest and CHANGELOG, matched by exact name).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/scripted.rs"]
#[allow(dead_code)]
mod scripted;
mod support;

use std::fs;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Stop;
use fs_release_chain::steps::{Frame, Step, Version};
use scripted::Scripted;
use support::{git, World};

fn world() -> World {
    let w = World::new();
    let put = |p: &str, t: &str| {
        let f = w.work().join(p);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, t).unwrap();
    };
    put(
        "crates/fs-rpc/Cargo.toml",
        "[package]\nname = \"fs-rpc\"\nversion = \"0.14.5\"\n",
    );
    put("crates/fs-rpc/CHANGELOG.md", "## 0.14.5\n\n- own\n");
    put(
        "crates/fs-rpc-service/Cargo.toml",
        "[package]\nname = \"fs-rpc-service\"\nversion = \"0.2.0\"\n",
    );
    put("crates/fs-rpc-service/CHANGELOG.md", "## 0.2.0\n\n- svc\n");
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "crates"]);
    w
}

fn run(w: &World, krate: Option<&str>, version: &str) -> Result<String, Stop> {
    let mut t = w.target();
    t.slug = "FreeSynergy-Net/fs-demo".into();
    t.version = version.to_string();
    t.krate = krate.map(str::to_string);
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let r = Scripted::new(w);
    let ctx = Ctx::new(t, Reach::Shared, Timing::standard(), &r, &w.clock);
    let head = w.head();
    Version
        .run(&Frame {
            ctx: &ctx,
            ledger: &ledger,
            head: &head,
        })
        .map(|n| n.text)
}

fn red(r: Result<String, Stop>) -> String {
    match r {
        Err(Stop::Red { line }) => line,
        other => panic!("expected red, got {other:?}"),
    }
}

#[test]
fn the_tag_of_a_per_crate_release_names_the_crate() {
    let w = world();
    let mut t = w.target();
    t.version = "0.14.5".into();
    assert_eq!(t.tag(), "v0.14.5");
    t.krate = Some("fs-rpc".into());
    assert_eq!(t.tag(), "fs-rpc-v0.14.5");
}

#[test]
fn a_per_crate_release_reads_its_own_manifest_and_changelog() {
    let w = world();
    assert!(run(&w, Some("fs-rpc"), "0.14.5")
        .unwrap()
        .contains("version 0.14.5"));
    assert!(
        run(&w, Some("fs-rpc-service"), "0.2.0").is_ok(),
        "the longer name is its own crate, no prefix match"
    );
}

#[test]
fn another_version_a_prefix_name_or_an_unknown_crate_is_red() {
    let w = world();
    assert!(red(run(&w, Some("fs-rpc"), "0.2.0")).contains("Cargo.toml says 0.14.5"));
    assert!(red(run(&w, Some("fs-r"), "0.14.5")).contains("no package named exactly fs-r"));
    assert!(red(run(&w, Some("other"), "0.14.5")).contains("no package named exactly other"));
}

#[test]
fn a_changelog_heading_that_is_not_the_version_of_the_crate_is_red() {
    let w = world();
    fs::write(
        w.work().join("crates/fs-rpc/CHANGELOG.md"),
        "## 0.14.4\n\n- old\n",
    )
    .unwrap();
    git(&w.work(), &["commit", "--quiet", "-am", "log"]);
    assert!(red(run(&w, Some("fs-rpc"), "0.14.5")).contains("first CHANGELOG heading is 0.14.4"));
}
