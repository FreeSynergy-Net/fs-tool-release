//! Test of the strict readers: GitHub URLs, slugs, configured origin.
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;

use fs_release_chain::origin::{configured_slug, slug_of};
use support::{git, World};

#[test]
fn only_the_two_exact_github_forms_are_accepted() {
    for good in [
        "https://github.com/FreeSynergy/fs-packages",
        "https://github.com/FreeSynergy/fs-packages.git",
        "git@github.com:FreeSynergy/fs-packages.git",
        "git@github.com:FreeSynergy/fs-packages",
    ] {
        assert_eq!(
            slug_of(good).as_deref(),
            Some("FreeSynergy/fs-packages"),
            "{good}"
        );
    }
    for bad in [
        "https://evil.example/github.com/FreeSynergy/fs-packages",
        "https://github.com.evil.example/FreeSynergy/fs-packages",
        "https://user@github.com/FreeSynergy/fs-packages",
        "http://github.com/FreeSynergy/fs-packages",
        "ssh://git@github.com/FreeSynergy/fs-packages",
        "https://github.com/FreeSynergy/fs-packages/",
        "https://github.com/FreeSynergy/fs-packages/extra",
        "https://github.com/FreeSynergy/f\u{0455}-store",
        "https://github.com/FreeSynergy/fs%2Dstore",
        "https://github.com/FreeSynergy/fs-packages\0",
        "https://github.com/FreeSynergy/..",
        "https://github.com/../fs-packages",
        "https://github.com/FreeSynergy/",
        "/srv/some/path",
        "",
    ] {
        assert_eq!(slug_of(bad), None, "{bad:?}");
    }
}

#[test]
fn the_configured_origin_must_agree_in_fetch_and_push_url() {
    let w = World::new();
    let runner = w.runner();
    let dir = w.root().join("catalog");
    assert_eq!(configured_slug(&runner, &dir).unwrap(), "Org/fs-catalog");
    git(
        &dir,
        &[
            "config",
            "remote.origin.pushurl",
            "https://github.com/Org/fs-catalog.git",
        ],
    );
    assert!(configured_slug(&runner, &dir).is_ok());
    git(
        &dir,
        &[
            "config",
            "remote.origin.pushurl",
            "https://github.com/Evil/fs-catalog.git",
        ],
    );
    assert!(configured_slug(&runner, &dir)
        .unwrap_err()
        .contains("two repos"));
    git(&dir, &["config", "--unset", "remote.origin.pushurl"]);
    git(
        &dir,
        &[
            "config",
            "remote.origin.url",
            "https://evil.example/github.com/Org/fs-catalog",
        ],
    );
    assert!(configured_slug(&runner, &dir)
        .unwrap_err()
        .contains("not https://github.com"));
    assert!(
        configured_slug(&runner, &w.root()).is_err(),
        "no repo, no origin"
    );
}
