//! Pattern: Arrange-Act-Assert (the registry switch of `pin-deps --registry`: config and lock source lines change, versions and checksums never, a leftover old address is listed and red).

use std::fs;

use fs_tool_ci::pin_deps::{run, switch_dir, PinDepsArgs, Switch};

const OLD: &str = "https://github.com/FreeSynergy-Net/fs-crates";
const NEW: &str = "https://repository.freesynergy.net/crates";

const LOCK: &str = "[[package]]\nname = \"fs-rpc\"\nversion = \"0.7.0\"\nsource = \"registry+https://github.com/FreeSynergy-Net/fs-crates\"\nchecksum = \"abc123\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"def456\"\n";
const CONFIG: &str =
    "[registries.freesynergy]\nindex = \"https://github.com/FreeSynergy-Net/fs-crates\"\n";

fn repo(config: &str, lock: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join(".cargo")).unwrap();
    fs::write(d.path().join(".cargo/config.toml"), config).unwrap();
    fs::write(d.path().join("Cargo.lock"), lock).unwrap();
    d
}

fn args(dir: &std::path::Path, check: bool) -> PinDepsArgs {
    PinDepsArgs {
        dir: dir.into(),
        set: vec![],
        registry: Some(NEW.into()),
        old_registry: Some(OLD.into()),
        count_old: None,
        check,
    }
}

#[test]
fn config_and_lock_sources_switch_and_nothing_else_changes() {
    let d = repo(CONFIG, LOCK);
    assert_eq!(run(&args(d.path(), false)), 0);
    let config = fs::read_to_string(d.path().join(".cargo/config.toml")).unwrap();
    assert!(config.contains("index = \"sparse+https://repository.freesynergy.net/crates/\""));
    let lock = fs::read_to_string(d.path().join("Cargo.lock")).unwrap();
    assert!(lock.contains("source = \"sparse+https://repository.freesynergy.net/crates/\""));
    assert!(
        lock.contains("registry+https://github.com/rust-lang/crates.io-index"),
        "other registries stay"
    );
    assert!(
        lock.contains("version = \"0.7.0\"")
            && lock.contains("checksum = \"abc123\"")
            && lock.contains("checksum = \"def456\"")
    );
    assert_eq!(
        lock.replace(
            "sparse+https://repository.freesynergy.net/crates/",
            "registry+https://github.com/FreeSynergy-Net/fs-crates"
        ),
        LOCK
    );
}

#[test]
fn check_writes_nothing_and_is_red_while_a_line_would_change() {
    let d = repo(CONFIG, LOCK);
    assert_eq!(run(&args(d.path(), true)), 1);
    assert_eq!(
        fs::read_to_string(d.path().join("Cargo.lock")).unwrap(),
        LOCK
    );
    assert_eq!(run(&args(d.path(), false)), 0);
    assert_eq!(run(&args(d.path(), true)), 0, "a switched repo is green");
}

#[test]
fn a_patch_block_and_a_script_that_name_the_old_address_are_left_and_red() {
    let d = repo(
        &format!("{CONFIG}\n[patch.\"{OLD}\"]\nfs-x = {{ path = \"../fs-x\" }}\n"),
        LOCK,
    );
    fs::create_dir_all(d.path().join("scripts")).unwrap();
    fs::write(d.path().join("scripts/x.sh"), format!("git clone {OLD}\n")).unwrap();
    let s = Switch::new(OLD, NEW).unwrap();
    let done = switch_dir(d.path(), &s, false);
    assert!(
        done.left
            .iter()
            .any(|l| l.starts_with(".cargo/config.toml:") && l.ends_with("patch block")),
        "{:?}",
        done.left
    );
    assert!(
        done.left
            .iter()
            .any(|l| l.starts_with("scripts/x.sh:1") && l.ends_with("old address")),
        "{:?}",
        done.left
    );
    assert_eq!(run(&args(d.path(), false)), 1);
}

#[test]
fn bad_addresses_are_refused() {
    assert!(Switch::new("registry+https://github.com/o/r", NEW).is_err());
    assert!(Switch::new(OLD, "http://example.org/crates").is_err());
    assert!(Switch::new(OLD, "https://user@example.org/crates").is_err());
    assert!(Switch::new("", NEW).is_err());
    let d = repo(CONFIG, LOCK);
    let mut a = args(d.path(), false);
    a.registry = Some("http://x".into());
    assert_eq!(run(&a), 2);
}

#[test]
fn the_trailing_slash_of_either_address_does_not_matter() {
    let d = repo(&CONFIG.replace("fs-crates\"", "fs-crates/\""), LOCK);
    let s = Switch::new(&format!("{OLD}/"), &format!("{NEW}/")).unwrap();
    let done = switch_dir(d.path(), &s, false);
    assert!(done.left.is_empty(), "{:?}", done.left);
    assert!(fs::read_to_string(d.path().join(".cargo/config.toml"))
        .unwrap()
        .contains("sparse+https://repository.freesynergy.net/crates/\""));
}

fn count_args(dir: &std::path::Path) -> PinDepsArgs {
    PinDepsArgs {
        dir: dir.into(),
        set: vec![],
        registry: None,
        old_registry: None,
        count_old: Some(OLD.into()),
        check: false,
    }
}

#[test]
fn count_mode_lists_every_lock_with_its_old_lines_writes_nothing_and_is_red_while_any_remain() {
    let d = tempfile::tempdir().unwrap();
    for (name, lock) in [("a", LOCK), ("b", "version = 3\n")] {
        fs::create_dir_all(d.path().join(name)).unwrap();
        fs::write(d.path().join(name).join("Cargo.lock"), lock).unwrap();
    }
    let counts = fs_tool_ci::pin_deps::count_dir(d.path(), OLD);
    assert_eq!(
        counts.locks,
        vec![("a/Cargo.lock".into(), 1), ("b/Cargo.lock".into(), 0)]
    );
    assert_eq!(counts.unreadable, Vec::<String>::new());
    assert_eq!(run(&count_args(d.path())), 1);
    assert_eq!(
        fs::read_to_string(d.path().join("a/Cargo.lock")).unwrap(),
        LOCK
    );
    fs::write(d.path().join("a/Cargo.lock"), "version = 3\n").unwrap();
    assert_eq!(run(&count_args(d.path())), 0);
}

#[test]
fn count_mode_a_missing_dir_and_an_empty_dir_are_rc_2_never_a_zero() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(run(&count_args(d.path())), 2);
    let gone = d.path().join("not-there");
    assert_eq!(
        fs_tool_ci::pin_deps::count_dir(&gone, OLD).unreadable.len(),
        1
    );
    assert_eq!(run(&count_args(&gone)), 2);
}

#[cfg(unix)]
#[test]
fn count_mode_lists_an_unreadable_lock_folder_and_a_symlinked_lock_and_is_rc_2() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let d = tempfile::tempdir().unwrap();
    for n in ["a", "b", "c"] {
        fs::create_dir_all(d.path().join(n)).unwrap();
    }
    fs::write(d.path().join("a/Cargo.lock"), "version = 3\n").unwrap();
    fs::write(d.path().join("c/real.lock"), LOCK).unwrap();
    symlink(d.path().join("c/real.lock"), d.path().join("c/Cargo.lock")).unwrap();
    fs::write(d.path().join("a/Cargo.lock"), LOCK).unwrap();
    fs::set_permissions(
        d.path().join("a/Cargo.lock"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    fs::set_permissions(d.path().join("b"), fs::Permissions::from_mode(0o000)).unwrap();
    let counts = fs_tool_ci::pin_deps::count_dir(d.path(), OLD);
    let rc = run(&count_args(d.path()));
    fs::set_permissions(
        d.path().join("a/Cargo.lock"),
        fs::Permissions::from_mode(0o644),
    )
    .unwrap();
    fs::set_permissions(d.path().join("b"), fs::Permissions::from_mode(0o755)).unwrap();
    // The symlink is always listed; the permission cases only when this user is refused (a root user is not).
    assert!(counts
        .unreadable
        .iter()
        .any(|u| u.contains("symlinked lock")));
    assert_eq!(rc, 2);
    if fs::read_to_string(d.path().join("a/Cargo.lock")).is_ok() {
        assert_ne!(counts.unreadable, Vec::<String>::new());
    }
}

#[test]
fn count_mode_counts_registry_and_sparse_forms_with_and_without_a_trailing_slash() {
    let d = tempfile::tempdir().unwrap();
    let lock = "source = \"registry+https://github.com/FreeSynergy-Net/fs-crates\"\nsource = \"registry+https://github.com/FreeSynergy-Net/fs-crates/\"\nsource = \"sparse+https://github.com/FreeSynergy-Net/fs-crates/\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
    fs::write(d.path().join("Cargo.lock"), lock).unwrap();
    assert_eq!(
        fs_tool_ci::pin_deps::count_dir(d.path(), OLD).locks,
        vec![("Cargo.lock".into(), 3)]
    );
}

#[test]
fn count_mode_counts_every_spelling_of_the_old_index_but_never_the_new_address() {
    let d = tempfile::tempdir().unwrap();
    let lock = concat!(
        "source = \"registry+https://github.com/FreeSynergy-Net/fs-crates.git\"\n",
        "source = \"registry+https://github.com/freesynergy-net/FS-CRATES\"\n",
        "source = \"git+ssh://git@github.com/FreeSynergy-Net/fs-crates\"\n",
        "source = \"registry+git@github.com:FreeSynergy-Net/fs-crates.git\"\n",
        "source = \"sparse+https://raw.githubusercontent.com/FreeSynergy-Net/Repository/main/crates/\"\n",
        "source = \"registry+https://github.com/rust-lang/crates.io-index\"\n",
    );
    fs::write(d.path().join("Cargo.lock"), lock).unwrap();
    assert_eq!(
        fs_tool_ci::pin_deps::count_dir(d.path(), OLD).locks,
        vec![("Cargo.lock".into(), 4)],
        "four spellings of the old index count, the new address and crates.io do not"
    );
    // a config names it too, in a patch header and in a comment
    fs::create_dir_all(d.path().join("a/.cargo")).unwrap();
    fs::write(d.path().join("a/Cargo.lock"), "version = 3\n").unwrap();
    assert_eq!(
        fs_tool_sys::registry_switch::count_old_config_lines(
            OLD,
            "[patch.\"https://github.com/FreeSynergy-Net/fs-crates.git\"]\n# was ssh://git@github.com/FreeSynergy-Net/fs-crates\n"
        ),
        2
    );
}

#[test]
fn count_mode_refuses_an_old_address_without_owner_and_repository() {
    assert!(fs_tool_sys::registry_switch::check_old("https://github.com").is_err());
    assert!(fs_tool_sys::registry_switch::check_old("https://github.com/FreeSynergy-Net").is_err());
    assert!(fs_tool_sys::registry_switch::check_old(OLD).is_ok());
}

#[test]
fn count_old_with_a_bare_host_or_owner_is_rc_2_never_a_false_zero() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("Cargo.lock"), LOCK).unwrap();
    for bad in [
        "https://github.com",
        "https://github.com/FreeSynergy-Net",
        "http://x/y/z",
        "",
    ] {
        let mut a = count_args(d.path());
        a.count_old = Some(bad.into());
        assert_eq!(run(&a), 2, "{bad:?}");
    }
    assert_eq!(
        run(&count_args(d.path())),
        1,
        "the real address still counts the old lines"
    );
}

#[test]
fn dependency_entries_that_name_the_old_source_switch_too() {
    let lock = "[[package]]\nname = \"fs-rpc\"\nversion = \"0.7.0\"\nsource = \"registry+https://github.com/FreeSynergy-Net/fs-crates\"\nchecksum = \"abc123\"\n\n[[package]]\nname = \"user\"\nversion = \"1.0.0\"\ndependencies = [\n \"fs-rpc 0.7.0 (registry+https://github.com/FreeSynergy-Net/fs-crates)\",\n \"serde\",\n]\n";
    let d = repo(CONFIG, lock);
    assert_eq!(run(&args(d.path(), false)), 0);
    let text = fs::read_to_string(d.path().join("Cargo.lock")).unwrap();
    assert!(text.contains(" \"fs-rpc 0.7.0 (sparse+https://repository.freesynergy.net/crates/)\","));
    assert!(text.contains("checksum = \"abc123\""));
    assert!(!text.contains("fs-crates"), "{text}");
    assert_eq!(
        run(&args(d.path(), true)),
        0,
        "a second run changes nothing"
    );
}

#[test]
fn a_dependency_entry_of_another_source_stays() {
    let lock = "[[package]]\nname = \"user\"\nversion = \"1.0.0\"\ndependencies = [\n \"serde 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)\",\n]\n";
    let d = repo(CONFIG, lock);
    assert_eq!(run(&args(d.path(), false)), 0);
    let text = fs::read_to_string(d.path().join("Cargo.lock")).unwrap();
    assert_eq!(text, lock);
}
