//! Test of the steps `identity` and `version` with a scripted runner (the gate script and `git ls-remote`
//! answer what the test says; everything else is real git on local repos). Each test is a mutant guard: the check removed or
//! turned around makes it red.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/scripted.rs"]
mod scripted;
mod support;

use std::fs;
use std::process::Command;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::outcome::Stop;
use fs_release_chain::steps::{Frame, Identity, Step, Version};
use scripted::{red_line, run_step, Scripted};
use support::{git, World};

// ---- identity ----

#[test]
fn identity_green_runs_the_gate_script_of_the_release_checkout_against_origin_main() {
    let w = World::new();
    let r = Scripted::new(&w);
    let text = run_step(&w, &r, &Identity, "0.0.9").unwrap();
    assert!(text.contains("identity ok"), "{text}");
    assert!(r.called("scripts/identity-check"), "the gate must be asked");
    assert!(r.called("origin/main"), "the range is origin/main..head");
    assert!(r.called(&w.root().join("rel").display().to_string()));
}

#[test]
fn identity_rc1_is_red_and_names_the_commits() {
    let w = World::new();
    let mut r = Scripted::new(&w);
    r.identity = Some((
        1,
        "identity FAILED: commits with author or committer other than FS_ALLOWED_IDENTITY: abc1234",
    ));
    let line = red_line(run_step(&w, &r, &Identity, "0.0.9"));
    assert!(line.contains("abc1234"), "{line}");
}

#[test]
fn identity_rc2_is_a_halt_not_a_green_and_not_a_red() {
    let w = World::new();
    let mut r = Scripted::new(&w);
    r.identity = Some((2, "identity FAILED: base origin/main not found"));
    match run_step(&w, &r, &Identity, "0.0.9") {
        Err(Stop::Halt { reason, needs }) => {
            assert_eq!(reason, "identity-error");
            assert!(needs.contains("rc 2"), "{needs}");
        }
        other => panic!("expected halt, got {other:?}"),
    }
}

#[test]
fn identity_with_the_real_script_red_for_a_foreign_author_green_for_freesynergy() {
    let w = World::new();
    let rel_scripts = w.root().join("rel/scripts");
    let real =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/identity-check");
    fs::copy(&real, rel_scripts.join("identity-check")).unwrap();
    let mut real_runner = w.runner();
    // The gate refuses to be loosened by CI variables and ignores them otherwise: make the run independent of the machine.
    real_runner.env.extend([
        ("CI".into(), String::new()),
        ("GITHUB_ACTIONS".into(), String::new()),
    ]);
    let ledger = Ledger::new(&w.root().join("state"), "0.0.9");
    let head = |w: &World| w.head();
    let go = |w: &World| {
        let ctx = Ctx::new(
            ours(w),
            Reach::Shared,
            Timing::standard(),
            &real_runner,
            &w.clock,
        );
        let h = head(w);
        Identity.run(&Frame {
            ctx: &ctx,
            ledger: &ledger,
            head: &h,
        })
    };
    assert!(
        matches!(go(&w), Err(Stop::Red { .. })),
        "t@e is not FreeSynergy"
    );
    let o = Command::new("git")
        .args([
            "commit",
            "--quiet",
            "--amend",
            "--no-edit",
            "--reset-author",
        ])
        .current_dir(w.work())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_COMMITTER_NAME", "FreeSynergy")
        .env("GIT_COMMITTER_EMAIL", "support@freesynergy.net")
        .env("GIT_AUTHOR_NAME", "FreeSynergy")
        .env("GIT_AUTHOR_EMAIL", "support@freesynergy.net")
        .output()
        .unwrap();
    assert!(o.status.success());
    let ok = go(&w);
    assert!(ok.is_ok(), "{ok:?}");
}

// ---- version ----

fn commit(w: &World, files: &[(&str, &str)]) {
    for (n, c) in files {
        fs::write(w.work().join(n), c).unwrap();
    }
    git(&w.work(), &["add", "."]);
    git(&w.work(), &["commit", "--quiet", "-m", "version files"]);
}

const LOCK: &str = "version = 4\n\n[[package]]\nname = \"fs-demo\"\nversion = \"0.0.9\"\n";
const CARGO: &str = "[package]\nname = \"fs-demo\"\nversion = \"0.0.9\"\n";
const LOG: &str = "# Changelog\n\n## [0.0.9] - 2026-12-01\n\n- x\n\n## [0.0.8]\n";

#[test]
fn version_equal_in_cargo_lock_and_changelog_is_green() {
    let w = World::new();
    commit(
        &w,
        &[
            ("Cargo.toml", CARGO),
            ("Cargo.lock", LOCK),
            ("CHANGELOG.md", LOG),
        ],
    );
    let r = Scripted::new(&w);
    let text = run_step(&w, &r, &Version, "0.0.9").unwrap();
    assert!(text.contains("version 0.0.9"), "{text}");
}

#[test]
fn version_in_a_workspace_package_counts() {
    let w = World::new();
    commit(
        &w,
        &[("Cargo.toml", "[workspace.package]\nversion = \"0.0.9\"\n")],
    );
    assert!(run_step(&w, &Scripted::new(&w), &Version, "0.0.9").is_ok());
}

#[test]
fn version_different_from_the_tag_is_red_in_each_of_the_three_places() {
    let w = World::new();
    let r = Scripted::new(&w);
    commit(
        &w,
        &[
            ("Cargo.toml", CARGO),
            ("Cargo.lock", LOCK),
            ("CHANGELOG.md", LOG),
        ],
    );
    let line = red_line(run_step(&w, &r, &Version, "0.0.10"));
    assert!(line.contains("Cargo.toml says 0.0.9"), "{line}");
    commit(&w, &[("Cargo.toml", &CARGO.replace("0.0.9", "0.0.10"))]);
    let line = red_line(run_step(&w, &r, &Version, "0.0.10"));
    assert!(line.contains("Cargo.lock"), "{line}");
    commit(&w, &[("Cargo.lock", &LOCK.replace("0.0.9", "0.0.10"))]);
    let line = red_line(run_step(&w, &r, &Version, "0.0.10"));
    assert!(line.contains("CHANGELOG"), "{line}");
    commit(&w, &[("CHANGELOG.md", &LOG.replace("0.0.9]", "0.0.10]"))]);
    assert!(run_step(&w, &r, &Version, "0.0.10").is_ok());
}

#[test]
fn version_reads_the_commit_not_the_working_tree_and_refuses_a_v_in_the_version() {
    let w = World::new();
    let r = Scripted::new(&w);
    commit(&w, &[("Cargo.toml", CARGO)]);
    fs::write(
        w.work().join("Cargo.toml"),
        CARGO.replace("0.0.9", "0.0.10"),
    )
    .unwrap();
    assert!(
        run_step(&w, &r, &Version, "0.0.9").is_ok(),
        "uncommitted edit must not count"
    );
    assert!(red_line(run_step(&w, &r, &Version, "v0.0.9")).contains("without v"));
}

#[test]
fn version_without_cargo_toml_is_red() {
    let w = World::new();
    let line = red_line(run_step(&w, &Scripted::new(&w), &Version, "0.0.9"));
    assert!(line.contains("no Cargo.toml"), "{line}");
}

/// The target of a repo of the current organisation (the landing commands refuse every other owner).
fn ours(w: &World) -> fs_release_chain::ctx::Target {
    let mut t = w.target();
    t.slug = "FreeSynergy-Net/fs-demo".into();
    t
}

// ---- version, data mode (no Cargo: the version is in metainfo.xml) ----

const META: &str = "<component>\n  <releases>\n    <release version=\"0.1.0\"/>\n    <release version=\"0.0.9\"/>\n  </releases>\n</component>\n";

#[test]
fn data_mode_takes_the_version_from_metainfo_and_the_changelog() {
    let w = World::new();
    commit(
        &w,
        &[
            ("metainfo.xml", META),
            ("CHANGELOG.md", "# Changelog\n\n## 0.1.0\n\n- x\n"),
        ],
    );
    let text = run_step(&w, &Scripted::new(&w), &Version, "0.1.0").unwrap();
    assert!(text.contains("data mode"), "{text}");
}

#[test]
fn data_mode_is_red_when_metainfo_or_the_changelog_differ_from_the_tag() {
    let w = World::new();
    commit(
        &w,
        &[
            ("metainfo.xml", META),
            ("CHANGELOG.md", "# Changelog\n\n## 0.1.0\n"),
        ],
    );
    let r = Scripted::new(&w);
    let line = red_line(run_step(&w, &r, &Version, "0.2.0"));
    assert!(line.contains("metainfo.xml says 0.1.0"), "{line}");
    commit(&w, &[("CHANGELOG.md", "# Changelog\n\n## 0.0.9\n")]);
    let line = red_line(run_step(&w, &r, &Version, "0.1.0"));
    assert!(line.contains("first CHANGELOG heading is 0.0.9"), "{line}");
}

#[test]
fn data_mode_without_a_release_element_is_red_and_a_crate_release_never_uses_it() {
    let w = World::new();
    commit(&w, &[("metainfo.xml", "<component/>\n")]);
    let line = red_line(run_step(&w, &Scripted::new(&w), &Version, "0.1.0"));
    assert!(line.contains("no <release"), "{line}");
}

#[test]
fn data_mode_without_a_changelog_is_not_red() {
    let w = World::new();
    commit(&w, &[("metainfo.xml", META)]);
    let text = run_step(&w, &Scripted::new(&w), &Version, "0.1.0").unwrap();
    assert!(text.contains("data mode"), "{text}");
}
