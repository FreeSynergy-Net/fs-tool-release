//! Pattern: Arrange-Act-Assert (the droppable versions of the generated index: kept are the locked ones and the newest of every compatible series).

use std::collections::BTreeMap;

use fs_tool_index_generator::{path_of, prune, Locked, Report, Row};

fn report(rows: &[(&str, &str)]) -> Report {
    let mut r = Report::default();
    for (name, vers) in rows {
        r.rows
            .entry((*name).to_string())
            .or_default()
            .push(Row::new(name, vers, "aa"));
    }
    r
}

fn locked(texts: &[&str]) -> Locked {
    let mut l = Locked::default();
    for t in texts {
        l.add_lock(t).unwrap();
    }
    l
}

fn lock_of(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(n, v)| format!("[[package]]\nname = \"{n}\"\nversion = \"{v}\"\n"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn kept(r: &Report, name: &str) -> Vec<String> {
    r.rows[name].iter().map(|row| row.vers.clone()).collect()
}

#[test]
fn p1_a_version_of_a_lock_is_kept_even_when_a_newer_one_of_its_series_exists() {
    let (out, dropped) = prune(
        report(&[("a", "1.0.0"), ("a", "1.1.0"), ("a", "1.2.0")]),
        &locked(&[&lock_of(&[("a", "1.0.0")])]),
    );
    assert_eq!(kept(&out, "a"), ["1.0.0", "1.2.0"]);
    assert_eq!(dropped, [("a".to_string(), "1.1.0".to_string())]);
}

#[test]
fn p2_the_highest_version_of_every_series_is_kept_without_any_lock() {
    let (out, dropped) = prune(
        report(&[
            ("a", "0.1.0"),
            ("a", "0.1.3"),
            ("a", "0.2.0"),
            ("a", "1.0.0"),
            ("a", "1.4.0"),
            ("a", "2.0.0"),
        ]),
        &Locked::default(),
    );
    assert_eq!(kept(&out, "a"), ["0.1.3", "0.2.0", "1.4.0", "2.0.0"]);
    assert_eq!(dropped.len(), 2);
}

#[test]
fn p3_every_zero_zero_version_is_its_own_series() {
    let (out, dropped) = prune(
        report(&[("a", "0.0.1"), ("a", "0.0.2"), ("a", "0.0.3")]),
        &Locked::default(),
    );
    assert_eq!(kept(&out, "a"), ["0.0.1", "0.0.2", "0.0.3"]);
    assert_eq!(dropped, Vec::<(String, String)>::new());
}

#[test]
fn p4_a_version_that_is_no_semver_string_is_never_dropped() {
    let (out, dropped) = prune(
        report(&[("a", "1.0.0"), ("a", "1.1.0"), ("a", "nightly")]),
        &Locked::default(),
    );
    assert!(kept(&out, "a").contains(&"nightly".to_string()));
    assert_eq!(dropped, [("a".to_string(), "1.0.0".to_string())]);
}

#[test]
fn p5_a_release_beats_its_own_pre_release_and_a_lone_pre_release_is_kept() {
    let (out, _) = prune(
        report(&[("a", "1.0.0-rc.1"), ("a", "1.0.0"), ("b", "2.0.0-rc.1")]),
        &Locked::default(),
    );
    assert_eq!(kept(&out, "a"), ["1.0.0"]);
    assert_eq!(kept(&out, "b"), ["2.0.0-rc.1"]);
}

#[test]
fn p6_the_locks_are_a_union_and_a_lock_of_another_name_keeps_nothing() {
    let l = locked(&[
        &lock_of(&[("a", "1.0.0")]),
        &lock_of(&[("a", "1.1.0"), ("other", "1.2.0")]),
    ]);
    assert_eq!(l.len(), 3);
    let (out, dropped) = prune(
        report(&[
            ("a", "1.0.0"),
            ("a", "1.1.0"),
            ("a", "1.2.0"),
            ("b", "1.0.0"),
            ("b", "1.2.0"),
        ]),
        &l,
    );
    assert_eq!(kept(&out, "a"), ["1.0.0", "1.1.0", "1.2.0"]);
    assert_eq!(kept(&out, "b"), ["1.2.0"]);
    assert_eq!(dropped, [("b".to_string(), "1.0.0".to_string())]);
}

#[test]
fn p7_the_files_hold_exactly_the_kept_rows_and_red_and_first_seen_carry_over() {
    let mut r = report(&[("a", "1.0.0"), ("a", "1.1.0")]);
    r.red.insert("fs-x".into(), "why".into());
    r.first_seen.push("a".into());
    let (out, _) = prune(r, &Locked::default());
    let text = &out.files[&path_of("a")];
    assert_eq!(text.lines().count(), 1);
    assert!(
        text.contains("\"vers\":\"1.1.0\"") && !text.contains("1.0.0"),
        "{text}"
    );
    assert_eq!(out.red["fs-x"], "why");
    assert_eq!(out.first_seen, ["a"]);
}

#[test]
fn p8_the_same_input_gives_the_same_files_twice() {
    let make = || {
        prune(
            report(&[
                ("b", "0.3.0"),
                ("a", "1.0.0"),
                ("a", "1.1.0"),
                ("b", "0.3.1"),
            ]),
            &locked(&[&lock_of(&[("a", "1.0.0")])]),
        )
    };
    let (one, d1) = make();
    let (two, d2) = make();
    assert_eq!(one.files, two.files);
    assert_eq!(d1, d2);
    let files: BTreeMap<_, _> = one.files.clone();
    assert_eq!(files.len(), 2);
}

#[test]
fn p9_a_lock_that_cannot_be_read_is_an_error_never_an_empty_keep_set() {
    let mut l = Locked::default();
    assert!(l.add_lock("this is = not [ toml").is_err());
    assert!(l.add_lock("[[package]]\nname = \"a\"\n").is_err());
    assert_eq!(l, Locked::default());
    assert!(l.add_lock("version = 3\n").is_ok());
    assert_eq!(l, Locked::default());
}

#[test]
fn p10_a_newer_pre_release_stays_in_addition_and_never_replaces_the_release() {
    let (out, dropped) = prune(
        report(&[("a", "1.0.0"), ("a", "1.1.0-rc.1"), ("a", "1.1.0-rc.2")]),
        &Locked::default(),
    );
    assert_eq!(kept(&out, "a"), ["1.0.0", "1.1.0-rc.2"]);
    assert_eq!(dropped, [("a".to_string(), "1.1.0-rc.1".to_string())]);
}

fn yank(mut r: Report, name: &str, vers: &str) -> Report {
    for row in r.rows.get_mut(name).unwrap() {
        if row.vers == vers {
            row.yanked = true;
        }
    }
    r
}

#[test]
fn p11_a_yanked_version_is_never_the_top_while_a_live_one_exists() {
    let r = yank(
        report(&[("a", "1.0.0"), ("a", "1.1.0"), ("a", "1.2.0")]),
        "a",
        "1.2.0",
    );
    let (out, dropped) = prune(r, &Locked::default());
    assert_eq!(kept(&out, "a"), ["1.1.0"]);
    assert_eq!(dropped.len(), 2);
}

#[test]
fn p12_a_series_that_is_all_yanked_keeps_its_newest_row_and_a_locked_yanked_row_stays() {
    let all_yanked = || {
        yank(
            yank(report(&[("a", "1.0.0"), ("a", "1.1.0")]), "a", "1.0.0"),
            "a",
            "1.1.0",
        )
    };
    let (out, _) = prune(all_yanked(), &Locked::default());
    assert_eq!(kept(&out, "a"), ["1.1.0"]);
    let (out, _) = prune(all_yanked(), &locked(&[&lock_of(&[("a", "1.0.0")])]));
    assert_eq!(kept(&out, "a"), ["1.0.0", "1.1.0"]);
}
