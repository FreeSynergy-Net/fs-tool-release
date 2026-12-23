//! Pattern: none (integration test: `yank` changes only `yanked`, is RED when repeated, and the semver baseline skips a yanked newest version; `check-index-lines` finds an own crate behind another registry).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use std::fs;

use fs_crate_index::{
    apply, check_lines, gate, index_file, scan, yank, CheckLinesArgs, Outcome, SemverArgs, YankArgs,
};
use support::{ok, run, World};

fn enter(w: &mut World, version: &str, answer: u32) {
    w.release(version, answer);
    let s = w.scan_args();
    assert_eq!(scan(&s).unwrap().entries, 3);
    apply(&w.apply_args(&s)).unwrap();
}

fn yank_args(w: &World, krate: &str, version: &str, reason: &str) -> YankArgs {
    YankArgs {
        registry_dir: w.reg.clone(),
        krate: krate.into(),
        version: version.parse().unwrap(),
        reason: reason.into(),
    }
}

fn semver_args(w: &mut World, version: &str) -> SemverArgs {
    w.n += 1;
    w.write_crates(version, 2);
    SemverArgs {
        registry: w.reg.to_string_lossy().into_owned(),
        package: "demo-base".into(),
        source: w.src.clone(),
        version: Some(version.parse().unwrap()),
        semver_checks: Some(w.ok_semver()),
        work_dir: w.root.join(format!("yank-work-{}", w.n)),
        strictly_lower: false,
        require_baseline: false,
    }
}

#[test]
fn yank_sets_only_the_flag_keeps_line_and_crate_writes_the_reason_and_is_red_twice() {
    let mut w = World::new();
    enter(&mut w, "0.0.7", 42);
    let file = w.reg.join(index_file("demo-base"));
    let before = fs::read_to_string(&file).unwrap();
    let msg = yank(&yank_args(
        &w,
        "demo-base",
        "0.0.7",
        "dependency not resolvable",
    ))
    .unwrap();
    assert!(msg.contains("demo-base 0.0.7 yanked"), "{msg}");
    let after = fs::read_to_string(&file).unwrap();
    // the SAME line with ONE value changed
    let (b, a): (serde_json::Value, serde_json::Value) = (
        serde_json::from_str(before.trim()).unwrap(),
        serde_json::from_str(after.trim()).unwrap(),
    );
    assert_eq!(b["yanked"], false);
    assert_eq!(a["yanked"], true);
    let (mut b2, mut a2) = (b.clone(), a.clone());
    b2["yanked"] = true.into();
    a2["yanked"] = true.into();
    assert_eq!(b2, a2, "only `yanked` may change");
    assert_eq!(after.lines().count(), 1, "the line stays");
    assert!(w
        .reg
        .join("crates/demo-base/demo-base-0.0.7.crate")
        .is_file());
    let log = ok(&run(&w.reg, "git", &["log", "-1", "--format=%B"], &[]));
    assert!(log.contains("reason: dependency not resolvable"), "{log}");
    // second call: RED, clear text, nothing changed
    let head = w.head();
    let e = format!(
        "{:#}",
        yank(&yank_args(&w, "demo-base", "0.0.7", "again")).unwrap_err()
    );
    assert!(e.contains("ALREADY yanked"), "{e}");
    assert_eq!(w.head(), head);
    // missing version, missing crate, no reason
    let e = format!(
        "{:#}",
        yank(&yank_args(&w, "demo-base", "9.9.9", "x")).unwrap_err()
    );
    assert!(e.contains("not in the index"), "{e}");
    let e = format!(
        "{:#}",
        yank(&yank_args(&w, "nope", "0.0.7", "x")).unwrap_err()
    );
    assert!(e.contains("not in the index"), "{e}");
    assert!(yank(&yank_args(&w, "demo-lib", "0.0.7", "  "))
        .unwrap_err()
        .to_string()
        .contains("--reason"));
}

#[test]
fn the_semver_baseline_skips_a_yanked_newest_version() {
    let mut w = World::new();
    enter(&mut w, "0.1.0", 42);
    enter(&mut w, "0.1.1", 42);
    let a = semver_args(&mut w, "0.1.2");
    assert_eq!(
        gate(&a).unwrap(),
        Outcome::Compared("0.1.1".parse().unwrap())
    );
    yank(&yank_args(&w, "demo-base", "0.1.1", "bad line")).unwrap();
    let a = semver_args(&mut w, "0.1.2");
    assert_eq!(
        gate(&a).unwrap(),
        Outcome::Compared("0.1.0".parse().unwrap()),
        "the next older version that is not yanked"
    );
    yank(&yank_args(&w, "demo-base", "0.1.0", "bad line")).unwrap();
    let a = semver_args(&mut w, "0.1.2");
    let o = gate(&a).unwrap();
    assert_eq!(o, Outcome::NoBaseline);
    assert!(o.line("demo-base").contains("no baseline"));
}

#[test]
fn check_index_lines_finds_an_own_crate_behind_another_registry_and_a_yank_clears_it() {
    let mut w = World::new();
    enter(&mut w, "0.0.7", 42);
    let args = CheckLinesArgs {
        registry_dir: w.reg.clone(),
        krate: None,
    };
    assert!(check_lines(&args).unwrap().contains("checked"));
    // the 0.2.0 fault: the dependency of demo-lib on demo-base names crates.io
    let file = w.reg.join(index_file("demo-lib"));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\"registry\":null"), "{text}");
    fs::write(
        &file,
        text.replace(
            "\"registry\":null",
            "\"registry\":\"https://github.com/rust-lang/crates.io-index\"",
        ),
    )
    .unwrap();
    ok(&run(&w.reg, "git", &["commit", "-qam", "bad line"], &[]));
    let e = format!("{:#}", check_lines(&args).unwrap_err());
    assert!(
        e.contains("demo-lib 0.0.7") && e.contains("demo-base") && e.contains("crates.io"),
        "{e}"
    );
    yank(&yank_args(&w, "demo-lib", "0.0.7", "bad line")).unwrap();
    let m = check_lines(&args).unwrap();
    assert!(m.contains("already yanked: demo-lib 0.0.7"), "{m}");
}
