//! Pattern: none (integration test: the source gate child of `scan` never gets the GitHub token of the scan step; the gate needs no GitHub access and its stderr is shown in the error).
#![cfg(unix)] // the test runs a stub gate (a fake executable)

mod support;

use std::fs;

use fs_crate_index::scan;
use support::{ok, run, World};

#[test]
fn the_source_gate_child_does_not_see_gh_token() {
    let mut w = World::new();
    w.write_crates("0.0.7", 42);
    let _ = fs::remove_file(w.src.join("Cargo.lock"));
    w.commit("release 0.0.7 (no lock)");
    ok(&run(
        &w.src,
        "git",
        &["tag", "-a", "-m", "release", "v0.0.7"],
        &[],
    ));
    let mut s = w.scan_args();
    let bin = w.root.join("gate-token.sh");
    fs::write(
        &bin,
        format!(
            "#!/bin/sh\necho \"token=${{GH_TOKEN:-unset}}\" > \"{}/gate-env.txt\"\nexit 0\n",
            w.root.display()
        ),
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    s.sources_gate = Some(bin);
    // this file holds one test, so no other thread reads the environment while it is set
    std::env::set_var("GH_TOKEN", "secret-token-value");
    let _ = scan(&s);
    std::env::remove_var("GH_TOKEN");
    let seen = fs::read_to_string(w.root.join("gate-env.txt")).expect("the gate ran");
    assert_eq!(seen.trim(), "token=unset", "{seen}");
}
