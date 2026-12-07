//! The tags of a module are those of its repo, not only those the shipped catalog lists (release of fs-tasks v0.0.15, run 47026583270: `version-unknown{module=planning, version=0.1.4}`
//! although the tag existed). The real binary and the shipped catalog; git is pointed at a local repo (`url.<base>.insteadOf`), so no network is used.
mod support;
use std::path::Path;
use std::process::Command;
use support::TASKS;

const REPO: &str = "https://github.com/FreeSynergy-Net/fs-module-planning";

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .status()
        .expect("git runs")
        .success();
    assert!(ok, "git {args:?}");
}

/// `fs-blueprint check` of a blueprint that names `planning` at `version`; `remote` stands in for the repo on GitHub.
fn check(case: &str, version: &str, remote: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("repo-tags-{case}"));
    let _ = std::fs::remove_dir_all(&dir);
    let (module, program) = (dir.join("module"), dir.join("program"));
    std::fs::create_dir_all(&module).unwrap();
    std::fs::create_dir_all(&program).unwrap();
    git(&module, &["init", "-q"]);
    git(&module, &["commit", "-q", "--allow-empty", "-m", "c"]);
    git(&module, &["tag", "-a", "v0.1.4", "-m", "v0.1.4"]);
    let blueprint = TASKS.replace("fs-todo", "planning").replace(
        "name = \"planning\"\nkind = \"standard\"\nversion = \"0.0.1\"",
        &format!("name = \"planning\"\nkind = \"standard\"\nversion = \"{version}\""),
    );
    std::fs::write(program.join("scaffold.toml"), blueprint).unwrap();
    let remote = if remote.is_empty() {
        module.display().to_string()
    } else {
        remote.to_string()
    };
    let out = Command::new(env!("CARGO_BIN_EXE_fs-blueprint"))
        .args(["check", "--repo"])
        .arg(&program)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", format!("url.{remote}.insteadOf"))
        .env("GIT_CONFIG_VALUE_0", REPO)
        .output()
        .expect("the binary runs");
    String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap()
}

#[test]
fn a_tag_of_the_module_repo_is_a_version_although_the_file_does_not_list_it() {
    let text = check("tagged", "0.1.4", "");
    assert!(text.contains("fs-blueprint:"), "{text}");
    assert!(!text.contains("version-unknown{module=planning"), "{text}");
}

#[test]
fn a_version_without_a_tag_is_still_refused() {
    let text = check("untagged", "0.1.9", "");
    assert!(
        text.contains("version-unknown{module=planning, version=0.1.9}"),
        "{text}"
    );
}

#[test]
fn a_repo_that_cannot_be_asked_is_refused_and_named() {
    let text = check("unreachable", "0.1.4", "/nonexistent/fs-module-planning");
    assert!(
        text.contains("version-unknown{module=planning, version=0.1.4}"),
        "{text}"
    );
    assert!(text.contains("cannot ask"), "{text}");
}
