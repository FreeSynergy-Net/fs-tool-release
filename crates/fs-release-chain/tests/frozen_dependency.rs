//! Pattern: none (test). `check-frozen-dependency`: a checkout that names a frozen repo through a pinned crate, a git url, a path or the lock is
//! red; a clean checkout is green; a file that cannot be parsed is an error (fail closed).

use fs_release_chain::frozen_dependency::check_dir;
use fs_release_chain::frozen_repos::FrozenRepos;
use std::fs;
use std::path::Path;

fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn frozen() -> FrozenRepos {
    FrozenRepos::parse(
        "[[repo]]\nname = \"fs-module-movie\"\nclass = \"sheet\"\nsince = \"2026-12-23\"\n\n[[repo]]\nname = \"fs-kernel-types\"\nclass = \"kernel\"\nsince = \"2026-12-23\"\n",
    )
    .unwrap()
}

fn package(deps: &str) -> String {
    format!("[package]\nname = \"fs-x\"\nversion = \"0.1.0\"\n\n[dependencies]\n{deps}\n")
}

#[test]
fn a_clean_checkout_is_green() {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    put(
        &t.path().join("Cargo.lock"),
        "[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
    );
    assert_eq!(
        check_dir(t.path(), &frozen(), None).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn a_crate_pinned_to_a_frozen_repo_is_red_also_under_a_rename() {
    let t = tempfile::tempdir().unwrap();
    // fs-conformance is pinned to fs-kernel-types in data/crate-owners-pinned.toml
    put(
        &t.path().join("Cargo.toml"),
        &package(
            "fs-conformance = \"0.1\"\nother = { package = \"fs-conformance\", version = \"0.1\" }\n",
        ),
    );
    let red = check_dir(t.path(), &frozen(), None).unwrap();
    assert_eq!(red.len(), 1, "{red:?}");
    assert!(
        red[0].contains("fs-conformance") && red[0].contains("fs-kernel-types"),
        "{red:?}"
    );
}

#[test]
fn a_git_or_path_dependency_naming_a_frozen_repo_is_red() {
    let t = tempfile::tempdir().unwrap();
    put(
        &t.path().join("crates/a/Cargo.toml"),
        &package(
            "m = { git = \"https://github.com/FreeSynergy-Net/fs-module-movie.git\" }\np = { path = \"../../../fs-module-movie/crates/x\" }\n",
        ),
    );
    put(
        &t.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/a\"]\n",
    );
    let red = check_dir(t.path(), &frozen(), None).unwrap();
    assert_eq!(red.len(), 2, "{red:?}");
    assert!(red
        .iter()
        .all(|r| r.contains("crates/a/Cargo.toml") && r.contains("fs-module-movie")));
}

#[test]
fn a_repo_name_that_only_starts_like_a_frozen_one_is_not_red() {
    let t = tempfile::tempdir().unwrap();
    put(
        &t.path().join("Cargo.toml"),
        &package("m = { git = \"https://github.com/FreeSynergy-Net/fs-module-movies-extra\" }\n"),
    );
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 0);
}

#[test]
fn a_lock_package_from_a_frozen_repo_is_red() {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    put(
        &t.path().join("Cargo.lock"),
        "[[package]]\nname = \"fs-movie\"\nversion = \"0.1.0\"\nsource = \"git+https://github.com/FreeSynergy-Net/fs-module-movie?rev=abc#abc\"\n\n[[package]]\nname = \"fs-conformance\"\nversion = \"0.1.0\"\n",
    );
    let red = check_dir(t.path(), &frozen(), None).unwrap();
    assert_eq!(red.len(), 2, "{red:?}");
    assert!(red.iter().all(|r| r.starts_with("Cargo.lock:")));
}

#[test]
fn what_cannot_be_read_is_an_error_not_green() {
    let t = tempfile::tempdir().unwrap();
    assert!(check_dir(t.path(), &frozen(), None).is_err());
    put(&t.path().join("Cargo.toml"), "[package\nbroken");
    assert!(check_dir(t.path(), &frozen(), None).is_err());
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    put(&t.path().join("Cargo.lock"), "not = [toml");
    assert!(check_dir(t.path(), &frozen(), None).is_err());
}

#[test]
fn a_path_that_starts_with_the_repo_name_is_red() {
    let t = tempfile::tempdir().unwrap();
    put(
        &t.path().join("Cargo.toml"),
        &package("p = { path = \"fs-module-movie/crates/x\" }\n"),
    );
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 1);
}

#[test]
fn patch_and_replace_tables_are_read() {
    let t = tempfile::tempdir().unwrap();
    put(
        &t.path().join("Cargo.toml"),
        &format!(
            "{}\n[patch.crates-io]\nq = {{ git = \"https://github.com/FreeSynergy-Net/fs-module-movie\" }}\n\n[replace]\nr = {{ path = \"../fs-module-movie\" }}\n",
            package("serde = \"1\"\n")
        ),
    );
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 2);
}

#[test]
fn a_checkout_is_not_red_for_its_own_crates() {
    let t = tempfile::tempdir().unwrap();
    // the checkout itself carries fs-conformance (pinned to the frozen fs-kernel-types): a fix release of that repo
    put(
        &t.path().join("Cargo.toml"),
        "[package]\nname = \"fs-conformance\"\nversion = \"0.1.1\"\n",
    );
    put(
        &t.path().join("Cargo.lock"),
        "[[package]]\nname = \"fs-conformance\"\nversion = \"0.1.1\"\n",
    );
    // only as the repo that carries the crate: without `--repo`, or as another repo, it is a frozen crate copied in
    assert_eq!(
        check_dir(t.path(), &frozen(), Some("fs-kernel-types"))
            .unwrap()
            .len(),
        0
    );
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 1);
    assert_eq!(
        check_dir(t.path(), &frozen(), Some("fs-other"))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_binary_without_a_lock_is_red_a_library_without_a_lock_is_not() {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 0);
    put(&t.path().join("src/main.rs"), "fn main() {}\n");
    let red = check_dir(t.path(), &frozen(), None).unwrap();
    assert_eq!(red.len(), 1, "{red:?}");
    assert!(red[0].starts_with("Cargo.lock is missing"));
}

#[test]
fn a_binary_without_a_lock_in_patch_mode_is_not_red_but_its_manifest_still_is() {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    put(&t.path().join("src/main.rs"), "fn main() {}\n");
    put(&t.path().join(".fs/ci-patch.toml"), "# patch\n");
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 0);
    put(
        &t.path().join("Cargo.toml"),
        &package("fs-conformance = \"0.1\"\n"),
    );
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_below_the_checkout_is_an_error_not_green() {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    put(
        &t.path().join("elsewhere/crates/x/Cargo.toml"),
        &package("fs-conformance = \"0.1\"\n"),
    );
    std::os::unix::fs::symlink(t.path().join("elsewhere"), t.path().join("linked")).unwrap();
    let error = check_dir(t.path(), &frozen(), None).unwrap_err();
    assert!(error.contains("symbolic link"), "{error}");
}

#[test]
fn a_binary_in_src_bin_without_a_lock_is_red() {
    let t = tempfile::tempdir().unwrap();
    put(&t.path().join("Cargo.toml"), &package("serde = \"1\"\n"));
    put(&t.path().join("src/bin/tool.rs"), "fn main() {}\n");
    assert_eq!(check_dir(t.path(), &frozen(), None).unwrap().len(), 1);
}
