//! Pattern: none (integration test): a unit with SEVERAL packages that needs a crate of another repo block of the same run (staged registry, source replacement)
//! is packaged one package at a time, so a package sees its sibling of the same tag (person 0.6.2: `fs-person-service` needs `fs-person ^0.6.2`, index run 49186696006).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_crate_index::{apply, scan};
use support::{ok, run, World};

/// Tag v0.5.4: `fs-kernel-registry`; `fs-interfaces` depends on it; `fs-iface-service` depends on `fs-interfaces` of the SAME tag.
fn kernel(w: &World) {
    let _ = fs::remove_dir_all(w.src.join("demo-base"));
    fs::write(
        w.src.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"fs-interfaces\", \"fs-kernel-registry\", \"fs-iface-service\"]\n",
    )
    .unwrap();
    let reg = "fs-kernel-registry = { path = \"../fs-kernel-registry\", version = \"0.5.4\", registry = \"freesynergy\" }\n";
    let ifc = "fs-interfaces = { path = \"../fs-interfaces\", version = \"0.5.4\", registry = \"freesynergy\" }\n";
    for (name, deps, lib) in [
        ("fs-kernel-registry", "", "pub fn id() -> u32 { 1 }\n"),
        ("fs-interfaces", reg, "pub use fs_kernel_registry::id;\n"),
        ("fs-iface-service", ifc, "pub use fs_interfaces::id;\n"),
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
fn a_sibling_of_the_same_tag_is_visible_when_the_unit_needs_the_staged_registry() {
    let mut w = World::new();
    kernel(&w);
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/types.git")).unwrap();
    // the allow line names the service BEFORE its core on purpose: the unit is ordered dependencies-first (order_units), so the parts follow that order
    let got = entered(
        &mut w,
        "owner/demo 0.5.4 fs-iface-service fs-interfaces\nowner/types 0.5.4 fs-kernel-registry\n",
    );
    assert_eq!(
        got,
        ["fs-kernel-registry", "fs-interfaces", "fs-iface-service"]
    );
}
