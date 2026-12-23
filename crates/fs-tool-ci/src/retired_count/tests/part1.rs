//! Pattern: Arrange-Act-Assert (the command over real git repos; the live state is `origin/main` after a fetch).

use super::support::*;

#[test]
fn c7_a_clean_repo_is_rc_0_and_one_old_dependency_is_rc_1() {
    let base = scratch("retired-c7");
    let clean = repo(
        &base,
        "fs-clean",
        &[(
            "Cargo.toml",
            "[package]\nname = \"a\"\n[dependencies]\nfs-kernel-types = \"0.2\"\n",
        )],
    );
    let dirty = repo(
        &base,
        "fs-dirty",
        &[(
            "Cargo.toml",
            "[package]\nname = \"b\"\n[dependencies]\nfs-types = \"0.1\"\n",
        )],
    );
    assert_eq!(
        count(&base, &[line("fs-clean", &clean)], &[("fs-clean", false)]),
        0
    );
    let both = [line("fs-clean", &clean), line("fs-dirty", &dirty)];
    assert_eq!(
        count(&base, &both, &[("fs-clean", false), ("fs-dirty", false)]),
        1
    );
}

#[test]
fn c8_the_live_state_is_origin_main_not_the_work_tree_and_a_stale_clone_is_fetched() {
    let base = scratch("retired-c8");
    let clone = repo(
        &base,
        "fs-r",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    let lines = [line("fs-r", &clone)];
    let org = [("fs-r", false)];
    // the work tree gets an old dependency that is not on origin: not counted
    std::fs::write(
        clone.join("Cargo.toml"),
        "[package]\nname = \"a\"\n[dependencies]\nfs-types = \"0.1\"\n",
    )
    .expect("write");
    assert_eq!(count(&base, &lines, &org), 0);
    // origin moves on after the clone: the fetch makes the count see it
    let origin = base.join("origins/FreeSynergy-Net/fs-r");
    std::fs::write(
        origin.join("Cargo.toml"),
        "[package]\nname = \"a\"\n[dependencies]\nfs-types = \"0.1\"\n",
    )
    .expect("write");
    git(&origin, &["commit", "-q", "-am", "old dependency"]);
    assert_eq!(count(&base, &lines, &org), 1);
}

#[test]
fn c9_an_unreadable_repo_is_red_and_archived_comes_from_the_listing() {
    let base = scratch("retired-c9");
    let missing = base.join("nowhere");
    assert_eq!(
        count(&base, &[line("fs-gone", &missing)], &[("fs-gone", false)]),
        1,
        "a failed fetch is red, never 0"
    );
    assert_eq!(
        count(&base, &[line("fs-old", &missing)], &[("fs-old", true)]),
        0,
        "archived by the listing"
    );
}

#[test]
fn c10_a_pointer_folder_in_its_home_repo_keeps_the_total_above_0() {
    let base = scratch("retired-c10");
    let home = repo(
        &base,
        "fs-home",
        &[(
            "crates/pointers/fs-types/Cargo.toml",
            "[package]\nname = \"fs-types\"\n",
        )],
    );
    assert_eq!(
        count(&base, &[line("fs-home", &home)], &[("fs-home", false)]),
        1
    );
}

#[test]
fn c11_a_bad_file_is_rc_2_and_a_bad_listing_is_rc_2() {
    let base = scratch("retired-c11");
    assert_eq!(
        count(&base, &["only-one-column".to_string()], &[("fs-x", false)]),
        2
    );
    let clean = repo(
        &base,
        "fs-clean",
        &[("Cargo.toml", "[package]\nname = \"a\"\n")],
    );
    assert_eq!(
        count(&base, &[line("fs-clean", &clean)], &[]),
        2,
        "an empty listing is an error, not a clean org"
    );
}
