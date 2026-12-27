//! Pattern: none (integration test): `lock` makes the lock of a library repo from the registry in its own commit, `lock --check` is the gate (complete, checksums of the index,
//! byte-equal to a lock made elsewhere), and a lock that is already tracked is never replaced.
#![cfg(unix)] // the test runs git and cargo of a Unix system

mod support;

use std::fs;

use fs_crate_index::lock::{lock, verify_index, LockArgs};
use support::{ok, run, World};

fn args(w: &World, ws: &std::path::Path, check: bool) -> LockArgs {
    LockArgs {
        workspace: ws.to_path_buf(),
        registry_dir: w.reg.clone(),
        check,
        same_as: None,
        index_url: w.url.clone(),
        scratch_dir: w.root.join("scratch"),
        commit: !check,
    }
}

#[test]
fn lock_is_made_in_its_own_commit_and_the_gate_reads_it_against_the_index() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    assert_eq!(fs_crate_index::scan(&s).unwrap().entries, 3);
    fs_crate_index::apply(&w.apply_args(&s)).unwrap();
    let c = w.consumer("~0.0.7");
    std::env::set_var("CARGO_HOME", w.cargo_home());
    fs::write(c.join(".gitignore"), "/target\n/Cargo.lock\n").unwrap();
    ok(&run(&c, "git", &["init", "-q", "-b", "main"], &[]));
    ok(&run(&c, "git", &["add", "-A"], &[]));
    ok(&run(&c, "git", &["commit", "-q", "-m", "consumer"], &[]));
    let line = lock(&args(&w, &c, false)).unwrap();
    assert!(line.contains("3 own packages"), "{line}");
    let log = ok(&run(&c, "git", &["log", "--format=%s", "-1"], &[]));
    assert!(log.starts_with("Cargo.lock:"), "{log}");
    assert!(!fs::read_to_string(c.join(".gitignore"))
        .unwrap()
        .contains("Cargo.lock"));
    assert_eq!(
        ok(&run(&c, "git", &["status", "--porcelain"], &[])).trim(),
        ""
    );
    // the gate: green, also byte-equal to a copy of itself
    assert!(lock(&args(&w, &c, true))
        .unwrap()
        .contains("3 own packages"));
    let copy = w.root.join("lock-copy");
    fs::copy(c.join("Cargo.lock"), &copy).unwrap();
    let mut a = args(&w, &c, true);
    a.same_as = Some(copy.clone());
    lock(&a).unwrap();
    fs::write(&copy, "different").unwrap();
    assert!(lock(&a).unwrap_err().to_string().contains("byte-equal"));
    // the index URL is the tool's argument: another one makes the real packages a foreign source (red), never "0 proven and green"
    let mut other = args(&w, &c, true);
    other.index_url = "https://evil.example/index".into();
    assert!(lock(&other)
        .unwrap_err()
        .to_string()
        .contains("only crates.io"));
    // a lock is made once: a tracked one is never replaced
    assert!(lock(&args(&w, &c, false))
        .unwrap_err()
        .to_string()
        .contains("already tracked"));
    // a committed lock whose checksum is not the index checksum is red
    let text = fs::read_to_string(c.join("Cargo.lock")).unwrap();
    let bad: String = text.replacen("checksum = \"", "checksum = \"00", 1);
    fs::write(c.join("Cargo.lock"), bad).unwrap();
    ok(&run(&c, "git", &["commit", "-q", "-am", "tampered"], &[]));
    assert!(lock(&args(&w, &c, true)).is_err());
}

#[test]
fn an_uncommitted_edit_never_decides_the_gate_and_the_scratch_is_inside_the_given_folder() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    fs_crate_index::scan(&s).unwrap();
    fs_crate_index::apply(&w.apply_args(&s)).unwrap();
    let c = w.consumer("~0.0.7");
    std::env::set_var("CARGO_HOME", w.cargo_home());
    fs::write(c.join(".gitignore"), "/target\n/Cargo.lock\n").unwrap();
    ok(&run(&c, "git", &["init", "-q", "-b", "main"], &[]));
    ok(&run(&c, "git", &["add", "-A"], &[]));
    ok(&run(&c, "git", &["commit", "-q", "-m", "consumer"], &[]));
    lock(&args(&w, &c, false)).unwrap();
    // a modified Cargo.toml (a new dependency that no lock holds) and an untracked one in a member folder change nothing
    let manifest = fs::read_to_string(c.join("Cargo.toml")).unwrap();
    fs::write(c.join("Cargo.toml"), format!("{manifest}serde = \"1\"\n")).unwrap();
    fs::create_dir_all(c.join("extra")).unwrap();
    fs::write(c.join("extra/Cargo.toml"), "not toml at all").unwrap();
    assert!(lock(&args(&w, &c, true))
        .unwrap()
        .contains("3 own packages"));
    let scratch = w.root.join("scratch");
    assert!(
        fs::read_dir(&scratch).unwrap().next().is_none(),
        "the scratch copy is removed"
    );
}

#[test]
fn a_foreign_source_and_zero_own_packages_are_refused_the_index_url_is_the_tools_not_the_workspaces(
) {
    let w = World::new();
    let reg = &w.reg;
    let own = format!("registry+{}", w.url);
    let io = "registry+https://github.com/rust-lang/crates.io-index";
    let lock_of = |source: &str| {
        format!("version = 4\n\n[[package]]\nname = \"demo-base\"\nversion = \"0.0.7\"\nsource = \"{source}\"\nchecksum = \"00\"\n")
    };
    // a package from another index (what a workspace config naming a foreign URL would produce) is refused, whatever its checksum
    let e = verify_index(
        lock_of("registry+https://evil.example/index").as_bytes(),
        reg,
        &own,
        false,
    )
    .unwrap_err();
    assert!(e.to_string().contains("only crates.io"), "{e}");
    // a git source is refused too
    assert!(verify_index(
        lock_of("git+https://evil.example/x").as_bytes(),
        reg,
        &own,
        false
    )
    .is_err());
    // crates.io only: fine when the manifests do not name the own registry, refused when they do (0 proven)
    assert_eq!(
        verify_index(lock_of(io).as_bytes(), reg, &own, false).unwrap(),
        0
    );
    let e = verify_index(lock_of(io).as_bytes(), reg, &own, true).unwrap_err();
    assert!(e.to_string().contains("nothing was proven"), "{e}");
    // a workspace member has no source and is skipped
    let member = "version = 4\n\n[[package]]\nname = \"m\"\nversion = \"0.1.0\"\n";
    assert_eq!(
        verify_index(member.as_bytes(), reg, &own, false).unwrap(),
        0
    );
}
