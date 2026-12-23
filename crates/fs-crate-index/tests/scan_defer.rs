//! Pattern: none (integration test): a tag whose own dependency minimum is neither in the index nor brought by an earlier unit of the run is DEFERRED
//! (a note, skipped, never red), and so is every unit that needs it; the other tags are entered. Once the dependency is entered, the tag follows
//! (the rpc 0.15.0 constellation: `fs-kernel-service-kit` was tagged before `fs-rpc 0.15.0`).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_crate_index::{apply, scan};
use support::{ok, run, World};

/// Tag v0.5.4: `fs-kernel-registry` (no own dependency), `fs-interfaces` and `fs-iface-service` (need it), `fs-missing` (the late one).
/// `fs-interfaces` needs `fs-missing`; `fs-iface-service` needs only `fs-interfaces` (so it waits for `fs-missing` through it).
fn kernel(w: &World) {
    kernel_at(w, None);
}

/// The same, the commit made at `date` (an old tag).
fn kernel_at(w: &World, date: Option<&str>) {
    let _ = fs::remove_dir_all(w.src.join("demo-base"));
    fs::write(
        w.src.join("Cargo.toml"),
        "[workspace]\nresolver = \"2\"\nmembers = [\"fs-interfaces\", \"fs-kernel-registry\", \"fs-iface-service\", \"fs-missing\"]\n",
    )
    .unwrap();
    let dep = |n: &str| {
        format!("{n} = {{ path = \"../{n}\", version = \"0.5.4\", registry = \"freesynergy\" }}\n")
    };
    let service = dep("fs-interfaces");
    for (name, deps, lib) in [
        (
            "fs-kernel-registry",
            String::new(),
            "pub fn id() -> u32 { 1 }\n",
        ),
        ("fs-missing", String::new(), "pub fn late() -> u32 { 2 }\n"),
        (
            "fs-interfaces",
            dep("fs-missing"),
            "pub use fs_missing::late;\n",
        ),
        (
            "fs-iface-service",
            service,
            "pub use fs_interfaces::late;\n",
        ),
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
    ok(&run(&w.src, "git", &["add", "-A"], &[]));
    let when = date.map(std::path::Path::new);
    let envs: Vec<(&str, &std::path::Path)> = when
        .into_iter()
        .flat_map(|d| [("GIT_COMMITTER_DATE", d), ("GIT_AUTHOR_DATE", d)])
        .collect();
    ok(&run(
        &w.src,
        "git",
        &["commit", "-q", "-m", "release 0.5.4"],
        &envs,
    ));
    ok(&run(
        &w.src,
        "git",
        &["tag", "-a", "-m", "release", "v0.5.4"],
        &envs,
    ));
}

/// Scan + apply with this allow list: the notes and the packages of the plan in its order. The scan is green.
fn entered(w: &mut World, allow: &str) -> (Vec<String>, Vec<String>) {
    fs::write(&w.allow, allow).unwrap();
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none(), "{r:?}");
    let done = apply(&w.apply_args(&s)).unwrap();
    assert_eq!(done.len(), r.entries);
    let plan = fs::read_to_string(s.out.join("plan.txt"))
        .unwrap()
        .lines()
        .map(|l| l.split('\t').nth(4).unwrap().to_string())
        .collect();
    (r.notes, plan)
}

#[test]
fn a_tag_with_an_unmet_minimum_is_deferred_with_what_needs_it_and_the_rest_is_entered() {
    let mut w = World::new();
    kernel(&w);
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/types.git")).unwrap();
    // `types` brings the registry; `demo` needs `fs-missing`, which no line names yet: it and the unit that needs it are deferred, the run is green
    let (notes, got) = entered(
        &mut w,
        "owner/types 0.5.4 fs-kernel-registry\nowner/demo 0.5.4 fs-iface-service fs-interfaces\n",
    );
    assert_eq!(got, ["fs-kernel-registry"]);
    let deferred: Vec<_> = notes.iter().filter(|n| n.starts_with("DEFERRED")).collect();
    assert_eq!(deferred.len(), 1, "{notes:?}");
    assert!(deferred[0].contains("fs-missing"), "{deferred:?}");
}

#[test]
fn the_deferred_tag_is_entered_when_its_minimum_is_there() {
    let mut w = World::new();
    kernel(&w);
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/types.git")).unwrap();
    entered(
        &mut w,
        "owner/types 0.5.4 fs-kernel-registry\nowner/demo 0.5.4 fs-iface-service fs-interfaces\n",
    );
    let (notes, got) = entered(
        &mut w,
        "owner/types 0.5.4 fs-kernel-registry fs-missing\nowner/demo 0.5.4 fs-iface-service fs-interfaces\n",
    );
    assert!(
        notes.iter().all(|n| !n.starts_with("DEFERRED")),
        "{notes:?}"
    );
    assert_eq!(got, ["fs-missing", "fs-interfaces", "fs-iface-service"]);
}

#[test]
fn a_unit_that_needs_a_deferred_unit_is_deferred_too() {
    let mut w = World::new();
    kernel(&w);
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/types.git")).unwrap();
    std::os::unix::fs::symlink(&w.src, w.root.join("owner/top.git")).unwrap();
    // `demo` brings `fs-interfaces` (needs the unlisted `fs-missing`: deferred); `top` brings only the service (needs `fs-interfaces`, which nobody brought)
    let (notes, got) = entered(
        &mut w,
        "owner/types 0.5.4 fs-kernel-registry\nowner/demo 0.5.4 fs-interfaces\nowner/top 0.5.4 fs-iface-service\n",
    );
    assert_eq!(got, ["fs-kernel-registry"]);
    let deferred: Vec<_> = notes.iter().filter(|n| n.starts_with("DEFERRED")).collect();
    assert_eq!(deferred.len(), 2, "{notes:?}");
    assert!(
        deferred.iter().any(|n| n.contains("fs-interfaces")),
        "{deferred:?}"
    );
}

#[test]
fn every_deferral_is_a_warning_in_the_job_summary() {
    let mut w = World::new();
    kernel(&w);
    fs::write(&w.allow, "owner/demo 0.5.4 fs-interfaces\n").unwrap();
    let mut s = w.scan_args();
    let summary = w.root.join("summary.md");
    s.step_summary = Some(summary.clone());
    let r = scan(&s).unwrap();
    assert!(r.error.is_none(), "{r:?}");
    let text = fs::read_to_string(summary).unwrap();
    assert!(text.contains("WARNING: DEFERRED"), "{text}");
}

#[test]
fn an_old_deferral_turns_the_scan_red_and_names_the_dependency() {
    let mut w = World::new();
    kernel_at(&w, Some("2020-01-01T00:00:00"));
    fs::write(&w.allow, "owner/demo 0.5.4 fs-interfaces\n").unwrap();
    let mut s = w.scan_args();
    s.defer_hours = 24;
    let r = scan(&s).unwrap();
    let e = r.error.expect("an old deferral is red");
    assert!(
        e.contains("DEFERRED TOO LONG") && e.contains("fs-missing"),
        "{e}"
    );
}

#[test]
fn a_damaged_index_file_is_red_and_never_a_silent_deferral() {
    let mut w = World::new();
    kernel(&w);
    // the registry holds a file for `fs-missing` that is not an index line
    let file = w.reg.join(fs_crate_index::guard::index_file("fs-missing"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "this is not json\n").unwrap();
    fs::write(&w.allow, "owner/demo 0.5.4 fs-interfaces\n").unwrap();
    let r = scan(&w.scan_args()).unwrap();
    let e = r.error.expect("a damaged index is red");
    assert!(e.contains("not an index line"), "{e}");
}
