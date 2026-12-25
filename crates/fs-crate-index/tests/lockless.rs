//! Pattern: none (integration test: a source repo WITHOUT a tracked `Cargo.lock`, decision 8e: libraries carry no lock).
//! `cargo package` then runs without `--locked`, so the source gates (`--sources-gate`) are mandatory: no binary or a red gate = red, a green gate = packaged.
//! A tracked lock keeps `--locked` (every other test file of this crate uses a lock).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;
use std::path::PathBuf;

use fs_crate_index::{lock_tracked, scan, ScanArgs};
use support::{ok, run, World};

/// A release in which `Cargo.lock` is NOT committed (and is removed again from the checkout, so the clone has none).
fn lockless(w: &mut World) -> ScanArgs {
    w.write_crates("0.0.7", 42);
    let _ = fs::remove_file(w.src.join("Cargo.lock"));
    w.commit("release 0.0.7 (no lock)");
    ok(&run(
        &w.src,
        "git",
        &["tag", "-a", "-m", "release", "v0.0.7"],
        &[],
    ));
    w.scan_args()
}

fn gate(w: &World, rc: u8) -> PathBuf {
    let bin = w.root.join(format!("gate-{rc}.sh"));
    fs::write(
        &bin,
        format!(
            "#!/bin/sh\necho \"$@\" > \"{}/gate-args.txt\"\nexit {rc}\n",
            w.root.display()
        ),
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    bin
}

#[test]
fn a_lockless_library_with_a_green_source_gate_is_packaged_without_locked() {
    let mut w = World::new();
    let mut s = lockless(&mut w);
    s.sources_gate = Some(gate(&w, 0));
    let r = scan(&s).unwrap();
    assert!(r.error.is_none() && r.entries == 3, "{r:?}");
    let args = fs::read_to_string(w.root.join("gate-args.txt")).unwrap();
    assert!(
        args.contains("check-sources")
            && args.contains("--kind library")
            && args.contains("--mode block"),
        "{args}"
    );
    assert!(!lock_tracked(&w.src), "the source repo has no tracked lock");
}

#[test]
fn a_lockless_library_without_the_source_gate_is_red_never_unchecked() {
    let mut w = World::new();
    let s = lockless(&mut w);
    let r = scan(&s).unwrap();
    assert!(r.entries == 0, "{r:?}");
    assert!(
        r.error
            .as_deref()
            .is_some_and(|e| e.contains("--sources-gate")),
        "{r:?}"
    );
}

#[test]
fn a_lockless_library_with_a_red_source_gate_is_red() {
    let mut w = World::new();
    let mut s = lockless(&mut w);
    s.sources_gate = Some(gate(&w, 1));
    let r = scan(&s).unwrap();
    assert!(r.entries == 0, "{r:?}");
    assert!(
        r.error
            .as_deref()
            .is_some_and(|e| e.contains("source gates red")),
        "{r:?}"
    );
}

#[test]
fn a_source_gate_that_rejects_the_subcommand_shows_its_stderr_and_exit_code() {
    // the gate binary is the wrong program (it does not know `check-sources`): its message is on stderr, and the scan must show it with the exit code, never an empty list
    let mut w = World::new();
    let mut s = lockless(&mut w);
    let bin = w.root.join("gate-wrong.sh");
    fs::write(
        &bin,
        "#!/bin/sh\necho \"unrecognized subcommand check-sources\" >&2\nexit 2\n",
    )
    .unwrap();
    ok(&run(&w.root, "chmod", &["+x", bin.to_str().unwrap()], &[]));
    s.sources_gate = Some(bin);
    let r = scan(&s).unwrap();
    assert!(r.entries == 0, "{r:?}");
    let e = r.error.as_deref().unwrap_or("");
    assert!(
        e.contains("exit 2") && e.contains("unrecognized subcommand check-sources"),
        "{r:?}"
    );
}

#[test]
fn a_committed_lock_keeps_locked_and_needs_no_source_gate() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    assert!(lock_tracked(&w.src));
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none() && r.entries == 3, "{r:?}");
}

#[test]
fn an_untracked_lock_file_does_not_count_as_a_lock() {
    let w = World::new();
    fs::write(w.src.join("Cargo.lock"), "version = 4\n").unwrap();
    assert!(!lock_tracked(&w.src));
}

#[test]
fn a_committed_but_outdated_lock_is_red_because_package_keeps_locked() {
    // review M4: the half "tracked lock -> --locked" of `package`. Without `--locked` cargo would quietly repair the stale lock and the tag would be entered.
    let mut w = World::new();
    w.write_crates("0.0.7", 42);
    let lock = w.src.join("Cargo.lock");
    let stale = fs::read_to_string(&lock)
        .unwrap()
        .replace("version = \"0.0.7\"", "version = \"0.0.6\"");
    fs::write(&lock, stale).unwrap();
    w.commit("release 0.0.7 (stale lock)");
    ok(&run(
        &w.src,
        "git",
        &["tag", "-a", "-m", "release", "v0.0.7"],
        &[],
    ));
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    assert!(r.entries == 0, "{r:?}");
    assert!(
        r.error
            .as_deref()
            .is_some_and(|e| e.contains("cargo package failed")),
        "{r:?}"
    );
}

#[test]
fn a_lockless_library_with_tests_examples_and_benches_is_packaged() {
    // fix1 (bug of release b84ef681): tests/examples/benches are no binaries. `package` only asks "is a lock tracked?", so such a library is never blocked by a binary guess.
    let mut w = World::new();
    w.write_crates("0.0.7", 42);
    for (dir, name, body) in [
        ("tests", "a.rs", "#[test]\nfn t() {}\n"),
        ("examples", "e.rs", "fn main() {}\n"),
    ] {
        let d = w.src.join("demo-base").join(dir);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(name), body).unwrap();
    }
    let _ = fs::remove_file(w.src.join("Cargo.lock"));
    w.commit("release 0.0.7 (no lock, with tests and examples)");
    ok(&run(
        &w.src,
        "git",
        &["tag", "-a", "-m", "release", "v0.0.7"],
        &[],
    ));
    let mut s = w.scan_args();
    s.sources_gate = Some(gate(&w, 0));
    let r = scan(&s).unwrap();
    assert!(r.error.is_none() && r.entries == 3, "{r:?}");
}
