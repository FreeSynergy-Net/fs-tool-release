//! Pattern: Arrange-Act-Assert (the per-repo test cfg: the closed list, the decision, the flags, the check leg of every repo and the run over a scratch checkout).

use std::fs;
use std::path::Path;

use fs_tool_ci::test_cfg::{findings, flags, parse, plan, Entry, Plan};

const LIST: &str = "[[cfg]]\nname = \"fs_os_fake\"\nrepos = [\"FreeSynergy-Net/fs-core-os\", \"FreeSynergy-Net/fs-os-linux\"]\n";

fn entries() -> Vec<Entry> {
    parse(LIST).expect("list")
}

fn names() -> Vec<String> {
    vec!["fs_os_fake".to_string()]
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().expect("parent")).expect("dir");
    fs::write(p, text).expect("file");
}

#[test]
fn t1_the_shipped_list_is_a_closed_list_that_names_the_fake() {
    let text =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/test-cfg.toml"))
            .expect("data");
    let e = parse(&text).expect("shipped list parses");
    assert!(e
        .iter()
        .any(|c| c.name == "fs_os_fake"
            && c.repos.iter().any(|r| r == "FreeSynergy-Net/fs-os-linux")));
}

#[test]
fn t2_a_bad_name_a_repeat_or_a_bad_repo_refuses_the_whole_list() {
    for evil in [
        "Fs_os_fake",
        "fs os",
        "fs_os_fake --cap-lints allow",
        "-C linker=x",
        "1abc",
        "",
    ] {
        let text = format!("[[cfg]]\nname = {evil:?}\nrepos = [\"FreeSynergy-Net/a\"]\n");
        assert!(parse(&text).is_err(), "name {evil:?}");
    }
    let dup =
        "[[cfg]]\nname = \"a\"\nrepos = [\"o/r\"]\n[[cfg]]\nname = \"a\"\nrepos = [\"o/r\"]\n";
    assert!(parse(dup).is_err(), "repeat");
    for repos in ["[]", "[\"noslash\"]", "[\"a b/c\"]", "[\"a/b/c\"]"] {
        let text = format!("[[cfg]]\nname = \"a\"\nrepos = {repos}\n");
        assert!(parse(&text).is_err(), "repos {repos}");
    }
    assert!(parse("not toml [").is_err());
}

#[test]
fn t3_a_listed_repo_runs_and_every_other_repo_and_every_tag_is_skipped() {
    let e = entries();
    assert_eq!(
        plan(&e, "FreeSynergy-Net/fs-core-os", "refs/heads/main"),
        Plan::Run(vec!["fs_os_fake".to_string()])
    );
    assert_eq!(
        plan(&e, "FreeSynergy-Net/fs-os-linux", ""),
        Plan::Run(vec!["fs_os_fake".to_string()])
    );
    assert!(matches!(
        plan(&e, "FreeSynergy-Net/fs-other", "refs/heads/main"),
        Plan::Skip(_)
    ));
    assert!(
        matches!(
            plan(&e, "freesynergy-net/fs-core-os", "refs/heads/main"),
            Plan::Skip(_)
        ),
        "the name is exact"
    );
    assert!(
        matches!(
            plan(&e, "FreeSynergy-Net/fs-core-os", "refs/tags/v0.1.0"),
            Plan::Skip(_)
        ),
        "never in a release leg"
    );
}

#[test]
fn t4_the_flags_keep_what_the_caller_carries_and_append_the_cfg() {
    assert_eq!(flags(None, "fs_os_fake"), "--cfg fs_os_fake");
    assert_eq!(flags(Some(""), "fs_os_fake"), "--cfg fs_os_fake");
    assert_eq!(flags(Some("  "), "fs_os_fake"), "--cfg fs_os_fake");
    assert_eq!(
        flags(Some("-C debuginfo=0"), "fs_os_fake"),
        "-C debuginfo=0 --cfg fs_os_fake"
    );
}

#[test]
fn t5_a_listed_cfg_set_by_the_repo_itself_is_red_in_every_place_it_can_hide() {
    for (rel, text, what) in [
        (
            ".cargo/config.toml",
            "[build]\nrustflags = [\"--cfg\", \"fs_os_fake\"]\n",
            "cargo config",
        ),
        (
            ".cargo/config",
            "[target.x.y]\nrustflags = [\"--cfg=fs_os_fake\"]\n",
            "old cargo config name",
        ),
        (
            "crates/a/build.rs",
            "fn main() { println!(\"cargo:rustc-cfg=fs_os_fake\"); }\n",
            "build script",
        ),
        (
            "crates/a/build.rs",
            "fn main() { println!(\"cargo::rustc-cfg=fs_os_fake\"); }\n",
            "build script, new spelling",
        ),
        (
            "Cargo.toml",
            "[package]\nname = \"a\"\nrustflags = [\"--cfg\", \"fs_os_fake\"]\n",
            "manifest",
        ),
        (
            ".github/workflows/check.yml",
            "env:\n  RUSTFLAGS: --cfg fs_os_fake\n",
            "workflow env",
        ),
        (
            ".github/workflows/release.yml",
            "      - run: cargo build\n        env: { RUSTFLAGS: \"--cfg fs_os_fake\" }\n",
            "workflow step",
        ),
    ] {
        let d = tempfile::tempdir().expect("dir");
        put(d.path(), rel, text);
        let f = findings(d.path(), &names());
        assert_eq!(f.len(), 1, "{what}: {f:?}");
        assert!(f[0].starts_with(&format!("{rel}:")), "{what}: {f:?}");
    }
}

#[test]
fn t6_what_is_no_setting_of_the_cfg_stays_green() {
    let d = tempfile::tempdir().expect("dir");
    // a conditional dependency and a check-cfg declaration name the cfg but do not switch it on
    put(d.path(), "Cargo.toml", "[target.'cfg(fs_os_fake)'.dependencies]\nfs-kit = \"1\"\n[lints.rust]\nunexpected_cfgs = { level = \"warn\", check-cfg = ['cfg(fs_os_fake)'] }\n");
    put(d.path(), "src/lib.rs", "#[cfg(fs_os_fake)]\npub mod kit;\n");
    put(
        d.path(),
        "crates/a/build.rs",
        "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); }\n",
    );
    put(
        d.path(),
        ".github/workflows/check.yml",
        "env:\n  RUSTFLAGS: -C debuginfo=0\n",
    );
    // a longer name is no word match, a build output folder is not read
    put(
        d.path(),
        ".cargo/config.toml",
        "[env]\nX = \"fs_os_fake_other\"\n",
    );
    put(
        d.path(),
        "target/debug/build.rs",
        "println!(\"cargo:rustc-cfg=fs_os_fake\");\n",
    );
    assert_eq!(findings(d.path(), &names()), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn t6b_a_link_to_a_file_that_is_no_watched_path_is_neither_followed_nor_a_finding() {
    let d = tempfile::tempdir().expect("dir");
    let outside = tempfile::tempdir().expect("outside");
    put(outside.path(), "notes.txt", "fs_os_fake\n");
    put(d.path(), "Cargo.toml", "[package]\nname = \"a\"\n");
    std::os::unix::fs::symlink(
        outside.path().join("notes.txt"),
        d.path().join("notes-link.txt"),
    )
    .expect("link");
    assert_eq!(findings(d.path(), &names()), Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn t6d_a_link_to_a_folder_is_red_whatever_it_is_called_and_a_loop_ends() {
    let outside = tempfile::tempdir().expect("outside");
    put(
        outside.path(),
        ".cargo/config.toml",
        "[build]\nrustflags = [\"--cfg\", \"fs_os_fake\"]\n",
    );
    put(
        outside.path(),
        "crate/Cargo.toml",
        "[package]\nname = \"c\"\n",
    );
    // a linked `.cargo` folder, a linked `.github` folder and a linked crate folder
    for (rel, target) in [
        (".cargo", outside.path().join(".cargo")),
        (".github", outside.path().join(".cargo")),
        ("crates/c", outside.path().join("crate")),
    ] {
        let d = tempfile::tempdir().expect("dir");
        let link = d.path().join(rel);
        fs::create_dir_all(link.parent().expect("parent")).expect("dir");
        std::os::unix::fs::symlink(&target, &link).expect("link");
        let f = findings(d.path(), &names());
        assert!(
            f.iter()
                .any(|x| x.starts_with(&format!("{rel}:"))
                    && x.contains("a folder is a symbolic link")),
            "{rel}: {f:?}"
        );
    }
    // a link to the checkout itself (a loop) ends and is one finding
    let d = tempfile::tempdir().expect("dir");
    put(d.path(), "Cargo.toml", "[package]\nname = \"a\"\n");
    std::os::unix::fs::symlink(d.path(), d.path().join("loop")).expect("loop");
    let f = findings(d.path(), &names());
    assert_eq!(f.len(), 1, "the loop ends and is one finding: {f:?}");
}

#[cfg(unix)]
#[test]
fn t6c_a_link_at_a_watched_path_is_itself_red_because_cargo_follows_it() {
    for (rel, target_rel) in [
        (".cargo/config.toml", "elsewhere/flags.toml"),
        (".cargo/config", "elsewhere/flags.toml"),
        ("crates/a/build.rs", "elsewhere/b.rs"),
        ("Cargo.toml", "elsewhere/m.toml"),
        (".github/workflows/check.yml", "elsewhere/w.yml"),
    ] {
        let d = tempfile::tempdir().expect("dir");
        put(
            d.path(),
            target_rel,
            "[build]\nrustflags = [\"--cfg\", \"fs_os_fake\"]\n",
        );
        let link = d.path().join(rel);
        fs::create_dir_all(link.parent().expect("parent")).expect("dir");
        std::os::unix::fs::symlink(d.path().join(target_rel), &link).expect("link");
        let f = findings(d.path(), &names());
        assert!(
            f.iter()
                .any(|x| x.starts_with(&format!("{rel}:")) && x.contains("symbolic link")),
            "{rel}: {f:?}"
        );
    }
}

#[cfg(unix)]
mod run {
    use std::fs;

    fn args(root: &std::path::Path, repo: &str, git_ref: &str, command: &[&str]) -> Vec<String> {
        let data = root.join("list.toml");
        fs::write(&data, super::LIST).expect("list");
        let mut a: Vec<String> = [
            "fs-ci",
            "test-cfg",
            "run",
            "--repo",
            repo,
            "--git-ref",
            git_ref,
            "--dir",
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        a.push(root.display().to_string());
        a.extend([
            "--data".to_string(),
            data.display().to_string(),
            "--target-base".to_string(),
            root.join("t").display().to_string(),
            "--".to_string(),
        ]);
        a.extend(command.iter().map(ToString::to_string));
        a
    }

    #[test]
    fn t7_a_listed_repo_runs_the_command_with_the_cfg_an_own_target_dir_and_the_marker() {
        let d = tempfile::tempdir().expect("dir");
        let out = d.path().join("seen.txt");
        let script = format!(
            "echo \"$RUSTFLAGS|$FS_TEST_CFG|$CARGO_TARGET_DIR\" >> {}",
            out.display()
        );
        let rc = fs_tool_ci::cli::main_with(args(
            d.path(),
            "FreeSynergy-Net/fs-core-os",
            "refs/heads/main",
            &["sh", "-c", &script],
        ));
        assert_eq!(rc, 0);
        let seen = fs::read_to_string(&out).expect("seen");
        let line = seen.lines().next().expect("one leg");
        let parts: Vec<&str> = line.split('|').collect();
        assert!(parts[0].ends_with("--cfg fs_os_fake"), "{line}");
        assert_eq!(parts[1], "fs_os_fake");
        assert!(parts[2].ends_with("t/target-cfg-fs_os_fake"), "{line}");
        assert_eq!(seen.lines().count(), 1);
    }

    #[test]
    fn t8_an_unlisted_repo_and_a_tag_run_do_not_run_the_command() {
        let d = tempfile::tempdir().expect("dir");
        let marker = d.path().join("ran.txt");
        let script = format!("echo x >> {}", marker.display());
        for (repo, git_ref) in [
            ("FreeSynergy-Net/fs-other", "refs/heads/main"),
            ("FreeSynergy-Net/fs-core-os", "refs/tags/v1.0.0"),
        ] {
            let rc =
                fs_tool_ci::cli::main_with(args(d.path(), repo, git_ref, &["sh", "-c", &script]));
            assert_eq!(rc, 0, "{repo} {git_ref}");
        }
        assert!(!marker.exists(), "the command never ran");
    }

    #[test]
    fn t9_a_failing_leg_keeps_its_code_and_bad_data_is_rc_2() {
        let d = tempfile::tempdir().expect("dir");
        let rc = fs_tool_ci::cli::main_with(args(
            d.path(),
            "FreeSynergy-Net/fs-core-os",
            "refs/heads/main",
            &["sh", "-c", "exit 7"],
        ));
        assert_eq!(rc, 7);
        let mut a = args(
            d.path(),
            "FreeSynergy-Net/fs-core-os",
            "refs/heads/main",
            &["true"],
        );
        let at = a.iter().position(|x| x == "--data").expect("data") + 1;
        fs::write(
            d.path().join("bad.toml"),
            "[[cfg]]\nname = \"Bad Name\"\nrepos = [\"o/r\"]\n",
        )
        .expect("bad");
        a[at] = d.path().join("bad.toml").display().to_string();
        assert_eq!(fs_tool_ci::cli::main_with(a), 2);
    }

    #[test]
    fn t10_the_clean_command_is_red_for_a_setting_and_green_for_a_clean_checkout() {
        let d = tempfile::tempdir().expect("dir");
        let data = d.path().join("list.toml");
        fs::write(&data, super::LIST).expect("list");
        let run = |root: &std::path::Path| {
            fs_tool_ci::cli::main_with(
                [
                    "fs-ci",
                    "test-cfg",
                    "clean",
                    "--dir",
                    &root.display().to_string(),
                    "--data",
                    &data.display().to_string(),
                ]
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            )
        };
        let clean = d.path().join("clean");
        super::put(&clean, "Cargo.toml", "[package]\nname = \"a\"\n");
        assert_eq!(run(&clean), 0);
        let dirty = d.path().join("dirty");
        super::put(
            &dirty,
            ".cargo/config.toml",
            "[build]\nrustflags = [\"--cfg\", \"fs_os_fake\"]\n",
        );
        assert_eq!(run(&dirty), 1);
    }
}
