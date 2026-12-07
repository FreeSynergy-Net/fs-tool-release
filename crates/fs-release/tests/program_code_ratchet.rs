//! Pattern: none (test). Gate `program-code`, the list and its ratchet, the command with its rc, the `git show` branch, unreadable files.

mod pcode;

use std::fs;

use fs_release::program_code::{check, ratchet, Level, List};
use pcode::*;

#[test]
fn ratchet_lets_it_shrink_and_vanish() {
    let base = list();
    let better = changed(|t| {
        t.replace("max_files = 3", "max_files = 2")
            .replace("max_lines = 10", "max_lines = 5")
    });
    assert_eq!(ratchet(&base, &better), Vec::<String>::new());
    let gone = changed(|t| t.split("[[legacy]]").next().unwrap().to_string());
    assert_eq!(ratchet(&base, &gone), Vec::<String>::new());
    assert_eq!(ratchet(&base, &base), Vec::<String>::new());
}

#[test]
fn mutant_ratchet_is_red_for_higher_later_new_and_loosened() {
    let base = list();
    let cases: [(&str, List); 5] = [
        (
            "files",
            changed(|t| t.replace("max_files = 3", "max_files = 4")),
        ),
        (
            "lines",
            changed(|t| t.replace("max_lines = 10", "max_lines = 11")),
        ),
        (
            "new legacy",
            changed(|t| {
                format!("{t}\n[[legacy]]\nrepo = \"o/n\"\nrepository_id = 5\nmax_files = 1\nmax_lines = 1\n")
            }),
        ),
        (
            "new library",
            changed(|t| format!("{t}\n[[library]]\nrepo = \"o/l\"\n")),
        ),
        (
            "new prefix",
            changed(|t| t.replace("\"module-\"", "\"module-\", \"x-\"")),
        ),
    ];
    for (what, new) in cases {
        let r = ratchet(&base, &new);
        assert_eq!(r.len(), 1, "{what}: {r:?}");
    }
}

#[test]
fn the_shipped_list_parses_has_no_end_field_and_ratchets_against_itself() {
    let text = include_str!("../../../data/program-code-legacy.toml");
    let l = List::parse(text).unwrap();
    assert_eq!(l.legacy.len(), 16);
    assert_eq!(ratchet(&l, &l), Vec::<String>::new());
    assert!(
        !text.contains("end =") && !text.contains("VORLÄUFIG"),
        "no end date, no placeholder"
    );
    let open: Vec<&str> = l
        .legacy
        .iter()
        .filter(|e| e.repository_id == 0)
        .map(|e| e.repo.as_str())
        .collect();
    assert_eq!(
        open,
        Vec::<&str>::new(),
        "every entry has the id of a real repository"
    );
    // fs-tasks is not listed (origin/main is data-only); old local names are not entries of their own
    for n in [
        "fs-tasks",
        "fs-history",
        "fs-hub",
        "fs-messenger",
        "fs-store",
        "fs-streaming",
        "fs-surveys",
        "fs-whiteboard",
        "fs-wiki",
    ] {
        assert!(
            l.legacy.iter().all(|e| !e.repo.ends_with(&format!("/{n}"))),
            "{n}"
        );
    }
    let mut ids: Vec<u64> = l.legacy.iter().map(|e| e.repository_id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), l.legacy.len(), "one entry per repository id");
    // id 0 never matches a CI run
    assert!(l.legacy_of(0).is_none());
    for e in l.legacy.iter().filter(|e| e.repository_id != 0) {
        assert!(l.legacy_of(e.repository_id).is_some(), "{}", e.repo);
    }
}

#[test]
fn ratchet_matches_an_entry_without_an_id_by_its_name() {
    let base = changed(|t| t.replace("repository_id = 777", "repository_id = 0"));
    assert_eq!(ratchet(&base, &base), Vec::<String>::new());
    let grown = changed(|t| {
        t.replace("repository_id = 777", "repository_id = 0")
            .replace("max_files = 3", "max_files = 4")
    });
    assert_eq!(ratchet(&base, &grown).len(), 1);
}

#[test]
fn the_command_has_rc_0_1_2_and_the_ratchet_modes() {
    let d = tree(CLEAN);
    let p = d.path().to_string_lossy().into_owned();
    let lf = tree(&[("l.toml", LIST)]);
    let l = lf.path().join("l.toml").to_string_lossy().into_owned();
    let (rc, out) = cli(&[&p, "--repo-id", "1", "--repo", "fs-x", "--list", &l]);
    assert_eq!(rc, 0, "{out}");
    let bad = tree(&with(&[("a.rs", "")]));
    let (rc, out) = cli(&[
        &bad.path().to_string_lossy(),
        "--repo-id",
        "1",
        "--repo",
        "fs-x",
        "--list",
        &l,
    ]);
    assert_eq!(rc, 1, "{out}");
    assert!(out.contains("red: [program-code] a.rs:"), "{out}");
    let (rc, _) = cli(&[&p]);
    assert_eq!(rc, 2, "ids missing");
    let (rc, _) = cli(&["/no/such/dir", "--repo-id", "1", "--repo", "x"]);
    assert_eq!(rc, 2);
    // ratchet through the command: a grown list is red, the same list is green
    let grown = tree(&[("g.toml", &LIST.replace("max_files = 3", "max_files = 9"))]);
    let g = grown.path().join("g.toml").to_string_lossy().into_owned();
    let (rc, out) = cli(&[&p, "--list-ratchet", "--list", &g, "--baseline", &l]);
    assert_eq!(rc, 1, "{out}");
    let (rc, out) = cli(&[&p, "--list-ratchet", "--list", &l, "--baseline", &l]);
    assert_eq!(rc, 0, "{out}");
}

#[cfg(unix)]
#[test]
fn an_unreadable_folder_or_file_is_never_green_rc_2() {
    use std::os::unix::fs::PermissionsExt;
    let d = tree(&with(&[("sealed/a.txt", "x\n"), ("locked.txt", "x\n")]));
    fs::set_permissions(d.path().join("sealed"), fs::Permissions::from_mode(0o000)).unwrap();
    fs::set_permissions(
        d.path().join("locked.txt"),
        fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    let readable = fs::read_dir(d.path().join("sealed")).is_ok();
    let (f, _, _) = check(d.path(), ID, "FreeSynergy-Net/fs-clean", &list());
    let (code, out) = cli(&[
        &d.path().to_string_lossy(),
        "--repo-id",
        "1",
        "--repo",
        "fs-clean",
    ]);
    fs::set_permissions(d.path().join("sealed"), fs::Permissions::from_mode(0o755)).unwrap();
    if readable {
        return; // running as root: the permission does not stop the read, nothing to prove
    }
    assert!(f.iter().any(|f| f.level == Level::Error), "{f:?}");
    assert_eq!(code, 2, "{out}");
}

#[test]
fn mutant_ratchet_is_red_when_a_library_repository_id_changes() {
    let base = changed(|t| {
        t.replace(
            "repo = \"FreeSynergy-Net/fs-oldlib\"",
            "repo = \"FreeSynergy-Net/fs-oldlib\"\nrepository_id = 5",
        )
    });
    let new = changed(|t| {
        t.replace(
            "repo = \"FreeSynergy-Net/fs-oldlib\"",
            "repo = \"FreeSynergy-Net/fs-oldlib\"\nrepository_id = 6",
        )
    });
    assert_eq!(ratchet(&base, &new).len(), 1);
    let to_zero = list();
    assert_eq!(ratchet(&base, &to_zero).len(), 1, "id dropped to 0");
}

#[test]
fn the_ratchet_reads_origin_main_with_git_show_and_a_git_error_is_never_green() {
    let grown = tree(&[("g.toml", &LIST.replace("max_files = 3", "max_files = 9"))]);
    let g = grown.path().join("g.toml").to_string_lossy().into_owned();
    let same = tree(&[("l.toml", LIST)]);
    let l = same.path().join("l.toml").to_string_lossy().into_owned();
    // origin/main has the list: same = green, grown = red
    let r = repo_with_origin_main(true);
    let p = r.path().to_string_lossy().into_owned();
    assert_eq!(cli(&[&p, "--list-ratchet", "--list", &l]).0, 0);
    let (rc, out) = cli(&[&p, "--list-ratchet", "--list", &g]);
    assert_eq!(rc, 1, "{out}");
    // origin/main exists but has no list yet: a first list, green
    let r0 = repo_with_origin_main(false);
    let (rc, out) = cli(&[&r0.path().to_string_lossy(), "--list-ratchet", "--list", &g]);
    assert_eq!(rc, 0, "{out}");
    assert!(out.contains("first list"), "{out}");
    // no origin/main at all: rc 2
    let none = tempfile::tempdir().unwrap();
    git(none.path(), &["init", "-q"]);
    assert_eq!(
        cli(&[
            &none.path().to_string_lossy(),
            "--list-ratchet",
            "--list",
            &l
        ])
        .0,
        2
    );
    // not a git repo at all: rc 2, never green
    let plain = tempfile::tempdir().unwrap();
    assert_eq!(
        cli(&[
            &plain.path().to_string_lossy(),
            "--list-ratchet",
            "--list",
            &l
        ])
        .0,
        2
    );
    // a broken list on origin/main: rc 2
    let bad = repo_with_origin_main(true);
    fs::write(
        bad.path().join("data/program-code-legacy.toml"),
        "not = [toml\n",
    )
    .unwrap();
    git(bad.path(), &["commit", "-q", "-am", "bad"]);
    git(
        bad.path(),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert_eq!(
        cli(&[
            &bad.path().to_string_lossy(),
            "--list-ratchet",
            "--list",
            &l
        ])
        .0,
        2
    );
}

#[test]
fn renamed_libraries_are_no_programs_and_a_bare_name_would_be_red_again() {
    let l = List::parse(include_str!("../../../data/program-code-legacy.toml")).unwrap();
    let d = tree(&[("src/lib.rs", "pub fn x() {}\n")]);
    for (id, new, old) in [
        (1_448_382_458, "fs-lib-identity", "fs-identity"),
        (1_468_218_977, "fs-lib-document", "fs-document"),
        (1_448_337_853, "fs-lib-jscalendar", "fs-jscalendar"),
        (1_462_640_485, "fs-module-access", "fs-access"),
    ] {
        let (_, signals, _) = check(d.path(), id, &format!("FreeSynergy-Net/{new}"), &l);
        assert!(signals.is_empty(), "{new}: {signals:?}");
        let (f, _, _) = check(d.path(), id, &format!("FreeSynergy-Net/{old}"), &l);
        assert!(f.iter().any(|f| f.level == Level::Red), "{old}: {f:?}");
    }
}
