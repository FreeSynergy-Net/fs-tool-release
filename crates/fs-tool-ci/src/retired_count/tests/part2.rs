//! Pattern: Arrange-Act-Assert (the command over real git repos; the live state is `origin/main` after a fetch).

use super::support::*;

#[test]
fn c12_a_live_repo_of_the_org_without_a_line_is_red_and_a_line_outside_the_org_is_red() {
    let base = scratch("retired-c12");
    let clean = repo(
        &base,
        "fs-clean",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    let lines = [line("fs-clean", &clean)];
    assert_eq!(
        count(
            &base,
            &lines,
            &[("fs-clean", false), ("fs-forgotten", false)]
        ),
        1,
        "a missing repo is never counted as clean"
    );
    assert_eq!(
        count(
            &base,
            &lines,
            &[
                ("fs-clean", false),
                ("fs-forgotten", true),
                ("website", false)
            ]
        ),
        0,
        "archived and non-fs repos need no line"
    );
    assert_eq!(
        count(&base, &lines, &[("fs-other", false)]),
        1,
        "a line that is not in the listing, and fs-other without a line"
    );
}

#[test]
fn c14_an_origin_on_another_host_is_red_and_the_listing_shows_non_fs_repos_as_not_looked_at() {
    let base = scratch("retired-c14");
    let clone = repo(
        &base,
        "fs-x",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    git(
        &clone,
        &[
            "remote",
            "set-url",
            "origin",
            "https://evil.example/FreeSynergy-Net/fs-x",
        ],
    );
    assert_eq!(
        count(
            &base,
            &[line("fs-x", &clone)],
            &[("fs-x", false), ("website", false)]
        ),
        1
    );
}

#[test]
fn c13_a_checkout_whose_origin_is_another_repo_is_red() {
    let base = scratch("retired-c13");
    let wrong = repo(
        &base,
        "fs-wrong",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    assert_eq!(
        count(&base, &[line("fs-right", &wrong)], &[("fs-right", false)]),
        1
    );
}

#[cfg(unix)]
#[test]
fn c15_a_hook_of_the_listed_checkout_never_runs() {
    use std::os::unix::fs::PermissionsExt;
    let base = scratch("retired-c15");
    let clone = repo(
        &base,
        "fs-hook",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    let marker = base.join("hook-ran");
    let hook = clone.join(".git/hooks/reference-transaction");
    std::fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", marker.display())).expect("hook");
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    // a new commit on origin so that the fetch has something to update (a reference transaction)
    let origin = base.join("origins/FreeSynergy-Net/fs-hook");
    std::fs::write(origin.join("note.txt"), "x").expect("write");
    git(&origin, &["add", "-A"]);
    git(&origin, &["commit", "-q", "-m", "more"]);
    assert_eq!(
        count(&base, &[line("fs-hook", &clone)], &[("fs-hook", false)]),
        0
    );
    assert!(!marker.exists(), "the hook of the listed checkout ran");
}

#[test]
fn c16_a_narrowed_fetch_refspec_still_sees_the_moved_main_of_the_origin() {
    let base = scratch("retired-c16");
    let clone = repo(
        &base,
        "fs-narrow",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    // the clone only maps another branch: a plain `fetch origin main` would leave refs/remotes/origin/main on the old commit
    git(
        &clone,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/other:refs/remotes/origin/other",
        ],
    );
    let origin = base.join("origins/FreeSynergy-Net/fs-narrow");
    std::fs::write(
        origin.join("Cargo.toml"),
        "[package]\nname = \"a\"\n[dependencies]\nfs-types = \"0.1\"\n",
    )
    .expect("write");
    git(&origin, &["commit", "-q", "-am", "old dependency"]);
    assert_eq!(
        count(&base, &[line("fs-narrow", &clone)], &[("fs-narrow", false)]),
        1,
        "the stale origin/main of a narrowed clone gave a false clean count"
    );
}
