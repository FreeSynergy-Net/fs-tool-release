//! `repo-init`: the CI callers of a new repo come from the embedded examples, pinned to the given sha, with the repo name in the release title;
//! nothing is overwritten and nothing is half written; a branch name, a short sha or a bad name is refused.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

use fs_tool_ci::repo_init::{files, run, RepoInitArgs};

const SHA: &str = "1784dac791d64527ac885ef7167a63de67a3558a";

#[test]
fn the_callers_are_pinned_named_and_have_no_open_ref() {
    let list = files("fs-format-okf", SHA).unwrap();
    let paths: Vec<&str> = list.iter().map(|f| f.0).collect();
    assert_eq!(
        paths,
        [
            ".github/workflows/check.yml",
            ".github/workflows/windows.yml",
            ".github/workflows/release.yml",
            ".fs/release.toml"
        ]
    );
    for (path, text) in &list[..3] {
        // the comment lines of the examples talk about `@main`; only the lines that act count
        let acting: Vec<&str> = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect();
        for l in &acting {
            assert!(!l.contains("@main"), "{path} names a moving ref: {l}");
            assert!(!l.contains("@0000000"), "{path} keeps the placeholder: {l}");
            assert!(!l.contains("@v0."), "{path} keeps a tag: {l}");
        }
        for l in acting
            .iter()
            .filter(|l| l.contains("uses: FreeSynergy-Net/fs-tool-release/"))
        {
            assert!(l.contains(&format!("@{SHA}")), "{path}: {l}");
        }
    }
    assert!(
        !list[2].1.contains("replace by the reviewed"),
        "the placeholder comment is gone"
    );
    let release = &list[2].1;
    assert!(release.contains("name: fs-format-okf"), "{release}");
    assert!(!release.contains("name: fs-components"));
    assert!(list[3].1.contains("required = [\"check\", \"windows\"]"));
}

#[test]
fn a_bad_ref_or_name_is_refused() {
    for r in ["main", "1784dac7", &SHA.to_uppercase(), &format!("{SHA}0")] {
        assert!(files("fs-x", r).is_err(), "{r}");
    }
    for n in ["x", "fs-", "FS-x", "fs-x y", "-fs-x"] {
        assert!(files(n, SHA).is_err(), "{n}");
    }
}

#[test]
fn it_writes_into_a_checkout_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let args = |d: &std::path::Path| RepoInitArgs::for_test(d, "fs-format-okf", SHA);
    assert_eq!(run(&args(dir.path())), 0);
    assert!(dir.path().join(".github/workflows/check.yml").is_file());
    assert!(dir.path().join(".fs/release.toml").is_file());
    let before = std::fs::read_to_string(dir.path().join(".fs/release.toml")).unwrap();
    assert_eq!(run(&args(dir.path())), 2, "a second run refuses");
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".fs/release.toml")).unwrap(),
        before
    );
    // one file there already: nothing at all is written
    let other = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(other.path().join(".github/workflows")).unwrap();
    std::fs::write(other.path().join(".github/workflows/windows.yml"), "mine\n").unwrap();
    assert_eq!(run(&args(other.path())), 2);
    assert!(!other.path().join(".github/workflows/check.yml").exists());
    assert!(!other.path().join(".fs").exists());
}

fn module_args(d: &std::path::Path) -> RepoInitArgs {
    let mut a = RepoInitArgs::for_test(d, "fs-module-task", SHA);
    a.set_kind("module");
    a
}

#[test]
fn a_module_repo_also_gets_a_workspace_a_crate_and_the_first_changelog_section() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(run(&module_args(dir.path())), 0);
    let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
    let ws = read("Cargo.toml");
    assert!(ws.contains("members = [\"crates/fs-task\"]"), "{ws}");
    assert!(ws.contains("repository = \"https://github.com/FreeSynergy-Net/fs-module-task\""));
    assert!(read("crates/fs-task/Cargo.toml").contains("name = \"fs-task\""));
    assert!(read("crates/fs-task/src/lib.rs").contains("//! Pattern:"));
    let log = read("CHANGELOG.md");
    assert!(
        log.contains("## 0.1.0") && log.contains("Working version"),
        "{log}"
    );
    for f in [
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "clippy.toml",
        ".cargo/config.toml",
        ".gitignore",
    ] {
        assert!(dir.path().join(f).is_file(), "{f}");
    }
    // the callers are still there, and a second run refuses
    assert!(dir.path().join(".github/workflows/check.yml").is_file());
    assert_eq!(run(&module_args(dir.path())), 2);
}

#[test]
fn a_dangling_link_at_one_of_the_paths_refuses_the_run() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".fs")).unwrap();
    std::os::unix::fs::symlink("/nowhere/at/all", dir.path().join(".fs/release.toml")).unwrap();
    let args = RepoInitArgs::for_test(dir.path(), "fs-x", SHA);
    assert_eq!(run(&args), 2);
    assert!(!dir.path().join(".github").exists(), "nothing was written");
}

#[test]
fn git_mode_makes_main_at_a_first_commit_and_a_landable_first_branch() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = module_args(dir.path());
    a.set_git();
    assert_eq!(run(&a), 0);
    let git = |args: &[&str]| {
        let o = std::process::Command::new("git")
            .arg("-C")
            .arg(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert!(o.status.success(), "{args:?}");
        String::from_utf8(o.stdout).unwrap()
    };
    assert_eq!(
        git(&["branch", "--show-current"]).trim(),
        "unreviewed/first-landing"
    );
    // main holds only the two description files; the branch holds the rest, one commit off main
    assert_eq!(git(&["ls-tree", "--name-only", "main"]).lines().count(), 2);
    assert_eq!(git(&["rev-list", "--count", "main..HEAD"]).trim(), "1");
    assert!(
        git(&["status", "--porcelain"]).is_empty(),
        "everything is committed"
    );
    // a git repo already there: refused, nothing written
    let mut again = module_args(dir.path());
    again.set_git();
    assert_eq!(run(&again), 2);
}

#[test]
fn git_mode_commits_under_the_organisation_identity_whatever_the_machine_says() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = module_args(dir.path());
    a.set_git();
    assert_eq!(run(&a), 0);
    let o = std::process::Command::new("git")
        .arg("-C")
        .arg(dir.path())
        .args(["log", "--format=%an <%ae> / %cn <%ce>", "-5"])
        .output()
        .unwrap();
    let log = String::from_utf8(o.stdout).unwrap();
    assert_eq!(log.lines().count(), 2, "{log}");
    for l in log.lines() {
        assert_eq!(
            l,
            "FreeSynergy <support@freesynergy.net> / FreeSynergy <support@freesynergy.net>"
        );
    }
}

#[test]
fn a_sheet_module_has_a_sheet_a_metainfo_and_no_cargo_anywhere() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = RepoInitArgs::for_test(dir.path(), "fs-module-game", SHA);
    a.set_kind("sheet");
    a.set_git();
    assert_eq!(run(&a), 0);
    let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
    assert!(read("commands.toml").contains("module = \"game\""));
    assert!(read("metainfo.xml").contains("<release version=\"0.1.0\"/>"));
    let release = read(".github/workflows/release.yml");
    assert!(release.contains("kind: module"), "{release}");
    assert!(release.contains("name: game"), "{release}");
    assert!(!release.contains("kind: library"));
    // the permissions and secrets a sheet release needs (a caller that grants less never starts: startup_failure of fs-module-task v0.1.0)
    for need in [
        "actions: read",
        "contents: write",
        "id-token: write",
        "attestations: write",
        "packages: write",
        "GPG_PRIVATE_KEY: ${{ secrets.GPG_PRIVATE_KEY }}",
        "GPG_PASSPHRASE: ${{ secrets.GPG_PASSPHRASE }}",
        "macos: false",
    ] {
        assert!(release.contains(need), "{need}: {release}");
    }
    for p in ["Cargo.toml", "Cargo.lock", "crates", "src", "clippy.toml"] {
        assert!(!dir.path().join(p).exists(), "{p} must not exist");
    }
    assert!(dir.path().join("CHANGELOG.md").is_file());
    assert!(
        dir.path().join("CHECKLIST.md").is_file(),
        "from the first commit of --git"
    );
}

#[test]
fn a_program_repo_without_rust_gets_the_three_callers_with_a_data_release_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = RepoInitArgs::for_test(dir.path(), "fs-people", SHA);
    a.set_kind("program");
    assert_eq!(run(&a), 0);
    let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
    let release = read(".github/workflows/release.yml");
    assert!(release.contains("kind: data"), "{release}");
    assert!(release.contains("name: fs-people"), "{release}");
    assert!(!release.contains("kind: library") && !release.contains("kind: module"));
    for need in [
        "actions: read",
        "contents: write",
        "id-token: write",
        "attestations: write",
        "packages: write",
        "GPG_PRIVATE_KEY: ${{ secrets.GPG_PRIVATE_KEY }}",
        "macos: false",
        &format!("release.yml@{SHA}"),
    ] {
        assert!(release.contains(need), "{need}: {release}");
    }
    assert!(read(".github/workflows/check.yml").contains(SHA));
    assert!(read(".github/workflows/windows.yml").contains(SHA));
    assert!(read(".fs/release.toml").contains("required"));
    // descriptions are written by hand: no program.toml, no manifest, no Cargo anywhere
    for p in [
        "program.toml",
        "Cargo.toml",
        "Cargo.lock",
        "CHANGELOG.md",
        "scaffold.toml",
    ] {
        assert!(!dir.path().join(p).exists(), "{p} must not be made");
    }
    // a second run overwrites nothing
    assert_eq!(run(&a), 2);
}
