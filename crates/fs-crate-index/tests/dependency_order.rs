//! Pattern: none (integration test): within ONE run a crate is packaged and entered after what it depends on, whatever the line order or the repo name
//! (fs-interfaces 0.5.4 and fs-kernel-registry 0.5.4 of one git repo, index runs 47820500397 and 47825988700).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_crate_index::{apply, scan};
use support::{ok, run, World};

/// Tag v0.5.4 with `fs-interfaces`, which depends on `fs-kernel-registry` of the same workspace.
fn kernel(w: &World) {
    let _ = fs::remove_dir_all(w.src.join("demo-base"));
    fs::write(
        w.src.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"fs-interfaces\", \"fs-kernel-registry\"]\n",
    )
    .unwrap();
    let dep = "fs-kernel-registry = { path = \"../fs-kernel-registry\", version = \"0.5.4\", registry = \"freesynergy\" }\n";
    for (name, deps, lib) in [
        ("fs-kernel-registry", "", "pub fn id() -> u32 { 1 }\n"),
        ("fs-interfaces", dep, "pub use fs_kernel_registry::id;\n"),
    ] {
        fs::create_dir_all(w.src.join(name).join("src")).unwrap();
        fs::write(w.src.join(name).join("src/lib.rs"), lib).unwrap();
        fs::write(
            w.src.join(name).join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.5.4\"\nedition = \"2021\"\nlicense = \"MIT\"\ndescription = \"demo\"\npublish = [\"freesynergy\"]\n\n[dependencies]\n{deps}"),
        )
        .unwrap();
    }
    ok(&run(&w.src, "cargo", &["generate-lockfile"], &[]));
    w.commit("release 0.5.4");
    ok(&run(
        &w.src,
        "git",
        &["tag", "-a", "-m", "release", "v0.5.4"],
        &[],
    ));
}

/// Scan + apply with this allow list; the packages of the plan in its order.
fn entered(w: &mut World, allow: &str) -> Vec<String> {
    fs::write(&w.allow, allow).unwrap();
    let s = w.scan_args();
    let before = w.head();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none(), "{r:?}");
    assert_eq!(w.head(), before, "scan never writes the registry");
    assert!(!s.work_dir.join(".cargo/config.toml").exists());
    let done = apply(&w.apply_args(&s)).unwrap();
    assert_eq!(done.len(), r.entries);
    fs::read_to_string(s.out.join("plan.txt"))
        .unwrap()
        .lines()
        .map(|l| l.split('\t').nth(4).unwrap().to_string())
        .collect()
}

#[test]
fn the_dependency_of_the_same_tag_is_entered_first_whatever_the_line_order() {
    let mut w = World::new();
    kernel(&w);
    let got = entered(
        &mut w,
        "owner/demo 0.5.4 fs-interfaces fs-kernel-registry\n",
    );
    assert_eq!(got, ["fs-kernel-registry", "fs-interfaces"]);
}

#[test]
fn a_dependency_planned_under_another_repo_block_is_visible_to_cargo_package() {
    let mut w = World::new();
    kernel(&w);
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/types.git")).unwrap();
    let got = entered(
        &mut w,
        "owner/demo 0.5.4 fs-interfaces\nowner/types 0.5.4 fs-kernel-registry\n",
    );
    assert_eq!(got, ["fs-kernel-registry", "fs-interfaces"]);
}

#[test]
fn a_dependency_that_is_neither_in_the_registry_nor_in_the_run_is_deferred_not_red() {
    let mut w = World::new();
    kernel(&w);
    fs::write(&w.allow, "owner/demo 0.5.4 fs-interfaces\n").unwrap();
    let r = scan(&w.scan_args()).unwrap();
    assert_eq!(r.entries, 0, "{r:?}");
    assert!(
        r.error.is_none(),
        "a deferred tag never turns the scan red: {r:?}"
    );
    assert!(
        r.notes
            .iter()
            .any(|n| n.starts_with("DEFERRED") && n.contains("fs-kernel-registry")),
        "{r:?}"
    );
}
