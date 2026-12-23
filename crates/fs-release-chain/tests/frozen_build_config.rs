//! Pattern: Arrange-Act-Assert (frozen module repos: a deleted cargo config or toolchain file is no pin when the result tree has no manifest and no lock; the tree decides, not the diff).

use fs_release_chain::frozen_repos::{
    refusals as refusals_at, FileChange, FrozenRepo, Head, Reason,
};

fn entry(switches: &[&str]) -> FrozenRepo {
    FrozenRepo {
        name: "fs-module-demo".into(),
        class: "sheet".into(),
        since: "2026-12-23".into(),
        value_switches: switches.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn change(path: &str, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        path: path.into(),
        old: old.map(str::to_string),
        new: new.map(str::to_string),
    }
}

const NO_CARGO: Head = Head {
    sheet: true,
    manifest_left: false,
    lock_left: false,
};

#[test]
fn deleting_a_cargo_config_is_free_when_no_manifest_and_no_lock_is_left() {
    let head = [
        change(".cargo/config.toml", Some("[profile.dev]\n"), None),
        change("rust-toolchain.toml", Some("[toolchain]\n"), None),
    ];
    assert_eq!(refusals_at(&entry(&[]), &head, NO_CARGO), []);
}

#[test]
fn a_config_delete_with_a_manifest_or_a_lock_left_and_an_added_or_changed_config_stay_red() {
    let delete = [change(".cargo/config.toml", Some("x"), None)];
    let manifest = Head {
        manifest_left: true,
        ..NO_CARGO
    };
    let lock = Head {
        lock_left: true,
        ..NO_CARGO
    };
    for head in [manifest, lock] {
        assert_eq!(
            refusals_at(&entry(&[]), &delete, head),
            [Reason::Pin(".cargo/config.toml".into())]
        );
    }
    for changed in [
        change(".cargo/config.toml", None, Some("[patch]\n")),
        change(".cargo/config.toml", Some("a"), Some("b")),
    ] {
        assert_eq!(
            refusals_at(&entry(&[]), &[changed], NO_CARGO),
            [Reason::Pin(".cargo/config.toml".into())]
        );
    }
}
