//! `package-probe`: a module release caller makes the head pack before anything is landed or tagged.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

#[path = "support/landing.rs"]
mod landing;
mod support;

use std::fs;

use fs_release_chain::ctx::{Ctx, Timing};
use fs_release_chain::ledger::Ledger;
use fs_release_chain::meta::Reach;
use fs_release_chain::runner::{self, Call};
use fs_tool_sys::outcome::Outcome;
use landing::{ready, target};
use support::{git, World};

const CALLER: &str =
    "on: push\njobs:\n  release:\n    with:\n      kind: module\n      name: demo\n";

fn probe(w: &World, sha: &str) -> Outcome {
    let t = target(w, sha, true);
    let runner = w.runner();
    let ledger = Ledger::new(&t.state_dir, &t.version);
    let ctx = Ctx::new(t, Reach::Local, Timing::standard(), &runner, &w.clock);
    let call = Call {
        id: "package-probe".to_string(),
        command: "package-probe".to_string(),
    };
    runner::execute_calls(&ctx, &ledger, &[call])
}

/// A head with a module release caller, and a `fs-blueprint` that ends with `code`.
fn module(code: i32) -> (World, String) {
    let (w, _) = ready();
    let work = w.work();
    fs::create_dir_all(work.join(".github/workflows")).unwrap();
    fs::write(work.join(".github/workflows/release.yml"), CALLER).unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "release caller"]);
    let fake = w.root().join("bin/fs-blueprint");
    let script = format!(
        "#!/bin/sh\ntest -f .github/workflows/release.yml || exit 9\necho 'error: settings-missing' >&2\nexit {code}\n"
    );
    fs::write(&fake, script).unwrap();
    support::executable(&fake);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    (w, sha)
}

#[test]
fn a_repo_without_a_release_caller_is_not_packed() {
    let (w, sha) = ready();
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

/// A release caller that exists at the head but cannot be shown (a gitlink in its place) is red, not "no release caller":
/// a failing `git show` used to pass.
#[test]
fn a_release_caller_git_cannot_show_is_red_not_a_pass() {
    let (w, _) = ready();
    let work = w.work();
    let link = "0123456789abcdef0123456789abcdef01234567,.github/workflows/release.yml";
    git(
        &work,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{link}"),
        ],
    );
    git(&work, &["commit", "--quiet", "-m", "caller is a gitlink"]);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    let o = probe(&w, &sha);
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("fail closed"), "{}", o.line());
}

#[test]
fn a_module_that_packs_passes() {
    let (w, sha) = module(0);
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

#[test]
fn a_module_that_does_not_pack_is_red() {
    let (w, sha) = module(1);
    let o = probe(&w, &sha);
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("settings-missing"), "{}", o.line());
}

/// A data-mode module (commands.toml + metainfo.xml, no Cargo.toml) is packed WITHOUT `--binary` and `--arch`, at the tag's version.
#[test]
fn a_data_mode_module_is_packed_without_binary_and_arch_at_the_tag_version() {
    let (w, _) = ready();
    let work = w.work();
    fs::create_dir_all(work.join(".github/workflows")).unwrap();
    fs::write(work.join(".github/workflows/release.yml"), CALLER).unwrap();
    // the fixture world holds a crate: a data-mode module has none
    for name in ["Cargo.toml", "Cargo.lock"] {
        let _ = fs::remove_file(work.join(name));
    }
    fs::write(work.join("commands.toml"), "contract = \"demo\"\n").unwrap();
    fs::write(work.join("metainfo.xml"), "<component/>\n").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "data-mode module"]);
    let seen = w.root().join("blueprint-args");
    let fake = w.root().join("bin/fs-blueprint");
    let script = format!("#!/bin/sh\necho \"$@\" > {}\nexit 0\n", seen.display());
    fs::write(&fake, script).unwrap();
    support::executable(&fake);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    let args = fs::read_to_string(&seen).unwrap();
    assert!(
        !args.contains("--binary") && !args.contains("--arch"),
        "{args}"
    );
    assert!(!args.contains("--pkg-version 0.0.0"), "{args}");
    assert!(
        args.contains("--pkg-version 0.0.9"),
        "the tag version of the fixture: {args}"
    );
}

/// A module head whose `fs-blueprint` refuses the MSI line only (the Windows place of a file is missing).
fn module_msi_refused(caller: &str) -> (World, String) {
    let (w, _) = ready();
    let work = w.work();
    fs::create_dir_all(work.join(".github/workflows")).unwrap();
    fs::write(work.join(".github/workflows/release.yml"), caller).unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "release caller"]);
    let fake = w.root().join("bin/fs-blueprint");
    let script = "#!/bin/sh\ncase \"$*\" in *' msi '*) echo 'fs-blueprint: no Windows place for /usr/share/x' >&2; exit 2;; esac\nexit 0\n";
    fs::write(&fake, script).unwrap();
    support::executable(&fake);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    (w, sha)
}

/// The release of a module builds a Windows MSI by default: a file with no Windows place is red BEFORE the tag.
#[test]
fn a_module_whose_msi_does_not_pack_is_red() {
    let (w, sha) = module_msi_refused(CALLER);
    let o = probe(&w, &sha);
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains("no Windows place"), "{}", o.line());
    assert!(o.line().contains("msi module"), "{}", o.line());
}

/// A caller that switches Windows off (`windows-targets: ""`) has no MSI to pack.
#[test]
fn a_module_without_windows_targets_packs_no_msi() {
    let caller = "on: push\njobs:\n  release:\n    with:\n      kind: module\n      name: demo\n      windows-targets: \"\"\n";
    let (w, sha) = module_msi_refused(caller);
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
}

const PIN: &str = "1896a0c6a24f48911121eebd61ec6c42e416c3a0";

fn pinned_caller() -> String {
    format!(
        "on: push\njobs:\n  release:\n    uses: Org/fs-tool-release/.github/workflows/release.yml@{PIN}\n    with:\n      kind: module\n      name: demo\n"
    )
}

/// A module head whose caller pins the tool at `PIN`. The `fs-blueprint` on PATH (the OLD one: the chain's own build) packs fine; a fake
/// `cargo` installs the blueprint of the pinned tool commit (what the release job builds) and that one ends with `code`.
fn pinned_module(code: i32) -> (World, String) {
    let (w, _) = ready();
    let work = w.work();
    fs::create_dir_all(work.join(".github/workflows")).unwrap();
    fs::write(work.join(".github/workflows/release.yml"), pinned_caller()).unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "--quiet", "-m", "release caller"]);
    let old = w.root().join("bin/fs-blueprint");
    fs::write(&old, "#!/bin/sh\nexit 0\n").unwrap();
    support::executable(&old);
    let cargo = w.root().join("bin/cargo");
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> {calls}\nroot=\nwhile [ $# -gt 0 ]; do [ \"$1\" = --root ] && root=$2; shift; done\nmkdir -p \"$root/bin\"\nprintf '#!/bin/sh\\necho \"fs-blueprint: catalog/commands.json is not what commands.toml generates\" >&2\\nexit {code}\\n' > \"$root/bin/fs-blueprint\"\nchmod +x \"$root/bin/fs-blueprint\"\n",
        calls = w.root().join("cargo-calls").display()
    );
    fs::write(&cargo, script).unwrap();
    support::executable(&cargo);
    let sha = git(&work, &["rev-parse", "HEAD"]);
    (w, sha)
}

/// The v0.4.1 case: the old blueprint packs, the pinned one refuses; the probe must be RED and name the pin.
#[test]
fn the_probe_packs_with_the_blueprint_of_the_pinned_tool_commit() {
    let (w, sha) = pinned_module(2);
    let o = probe(&w, &sha);
    assert!(!matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(
        o.line().contains("not what commands.toml generates"),
        "{}",
        o.line()
    );
    let calls = fs::read_to_string(w.root().join("cargo-calls")).unwrap();
    assert!(
        calls.contains(&format!("--rev {PIN}")) && calls.contains("fs-blueprint"),
        "{calls}"
    );
    assert!(
        calls.contains("--target-dir") && calls.contains("blueprint-target"),
        "{calls}"
    );
}

#[test]
fn a_pinned_blueprint_that_packs_is_green_and_the_line_names_its_commit() {
    let (w, sha) = pinned_module(0);
    let o = probe(&w, &sha);
    assert!(matches!(o, Outcome::Done { .. }), "{}", o.line());
    assert!(o.line().contains(&PIN[..7]), "{}", o.line());
}
