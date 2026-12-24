//! Pattern: Arrange-Act-Assert (the registry index reader of the frozen guard: one read per crate, never the run-poll sleep).
#![cfg(unix)]

mod support;

use std::fs;
use std::time::Duration;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::frozen_conversion::RegistryIndex;
use fs_release_chain::index_repo::GhIndex;
use fs_release_chain::meta::Reach;
use fs_tool_sys::sys::Clock;
use support::World;

fn rows() -> String {
    let line =
        |v: &str| format!("{{\"name\":\"fs-demo-a\",\"vers\":\"{v}\",\"cksum\":\"sum-{v}\"}}\n");
    line("0.1.1") + &line("0.1.2")
}

#[test]
fn the_index_is_read_once_per_crate_without_waiting_and_a_missing_one_is_none() {
    let w = World::new();
    fs::write(w.fake().join("index-fs-demo-a"), rows()).unwrap();
    let runner = w.runner();
    let ctx = Ctx::new(
        w.target(),
        Reach::Local,
        Timing::standard(),
        &runner,
        &w.clock,
    );
    let index = GhIndex::new(&ctx);
    let before = w.clock.now();
    assert_eq!(
        index.checksum("fs-demo-a", "0.1.1").unwrap(),
        Some("sum-0.1.1".into())
    );
    assert_eq!(
        index.checksum("fs-demo-a", "0.1.2").unwrap(),
        Some("sum-0.1.2".into())
    );
    assert_eq!(index.checksum("fs-demo-a", "9.9.9").unwrap(), None);
    assert_eq!(index.checksum("fs-demo-b", "0.1.0").unwrap(), None);
    assert_eq!(
        w.clock.now(),
        before,
        "no sleep between the reads (the poll throttle is for run lists)"
    );
    let calls = fs::read_to_string(w.fake().join("calls.log")).unwrap();
    let asked = calls
        .lines()
        .filter(|l| l.contains("fs-crates/contents/"))
        .count();
    assert_eq!(asked, 2, "one read per crate name: {calls}");
    assert!(before <= Duration::from_secs(10_000_000));
}
