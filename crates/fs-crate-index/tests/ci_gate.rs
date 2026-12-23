//! Pattern: none (integration test): the CI gate at the exact tag commit is fail-closed (fs-components 0.2.0: run 46822333440 red, entered anyway).
//! Unit cases for the rule (`verdict`) and scan cases with a fake `gh` that records its arguments (mutant-proof: red fake, `exit 1` fake, URL check).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)
mod support;

use fs_crate_index::ci::verdict;
use fs_crate_index::scan;
use support::{ok, run, World};

/// (id, name, `head_branch`, status, conclusion, `run_attempt`)
type R<'a> = (u64, &'a str, &'a str, &'a str, &'a str, u64);

fn runs_n(total: usize, items: &[R]) -> String {
    let v: Vec<String> = items
        .iter()
        .map(|(i, n, b, s, c, a)| {
            format!(r#"{{"id":{i},"name":"{n}","head_branch":"{b}","status":"{s}","conclusion":"{c}","run_attempt":{a}}}"#)
        })
        .collect();
    format!(
        r#"{{"total_count":{total},"workflow_runs":[{}]}}"#,
        v.join(",")
    )
}
fn runs(items: &[R]) -> String {
    runs_n(items.len(), items)
}

#[test]
fn green_if_the_tag_run_is_green_and_no_other_run_failed() {
    let j = runs(&[(1, "check", "v1", "completed", "success", 1)]);
    assert_eq!(verdict(&j, "check", "v1"), Ok(vec![1]));
    let e = verdict(
        &runs(&[
            (1, "check", "v1", "completed", "success", 1),
            (2, "check", "main", "completed", "failure", 1),
        ]),
        "check",
        "v1",
    )
    .unwrap_err();
    assert!(e.contains("run 2"), "{e}");
}

#[test]
fn m1_a_cancelled_main_run_does_not_block_a_green_tag_but_a_cancelled_tag_run_does() {
    let green = runs(&[
        (1, "check", "main", "completed", "cancelled", 1),
        (2, "check", "v1", "completed", "success", 1),
        (3, "windows", "main", "completed", "failure", 1),
    ]);
    assert_eq!(verdict(&green, "check", "v1"), Ok(vec![2]));
    let red = runs(&[
        (1, "check", "main", "completed", "success", 1),
        (2, "check", "v1", "completed", "cancelled", 1),
    ]);
    assert!(verdict(&red, "check", "v1").unwrap_err().contains("run 2"));
    let timed = runs(&[
        (1, "check", "unreviewed/x", "completed", "timed_out", 1),
        (2, "check", "v1", "completed", "success", 1),
    ]);
    assert!(verdict(&timed, "check", "v1")
        .unwrap_err()
        .contains("run 1"));
}

#[test]
fn m2_a_rerun_of_the_tag_run_is_red() {
    let j = runs(&[(5, "check", "v1", "completed", "success", 2)]);
    let e = verdict(&j, "check", "v1").unwrap_err();
    assert!(
        e.contains("run 5 attempt 2") && e.contains("new tag"),
        "{e}"
    );
}

#[test]
fn m3_not_all_runs_read_is_red() {
    let j = runs_n(101, &[(1, "check", "v1", "completed", "success", 1)]);
    assert!(verdict(&j, "check", "v1")
        .unwrap_err()
        .contains("not all read"));
    assert!(verdict(r#"{"workflow_runs":[]}"#, "check", "v1").is_err());
}

#[test]
fn missing_running_or_unreadable_is_red() {
    assert!(verdict(
        &runs(&[(3, "windows", "v1", "completed", "success", 1)]),
        "check",
        "v1"
    )
    .is_err());
    assert!(verdict(
        &runs(&[(1, "check", "main", "completed", "success", 1)]),
        "check",
        "v1"
    )
    .is_err());
    assert!(verdict(
        &runs(&[(4, "check", "v1", "in_progress", "", 1)]),
        "check",
        "v1"
    )
    .is_err());
    assert!(verdict("not json", "check", "v1").is_err());
    assert!(verdict("{}", "check", "v1").is_err());
}

fn two_tags(w: &mut World) {
    w.release("0.0.7", 42);
    w.release("0.0.8", 43);
}
fn tag_commit(w: &World, tag: &str) -> String {
    ok(&run(
        &w.src,
        "git",
        &["rev-parse", &format!("{tag}^{{commit}}")],
        &[],
    ))
    .trim()
    .into()
}
fn crates_in(dir: &std::path::Path) -> Vec<String> {
    let mut v = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "crate") {
                v.push(p.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    v
}

#[test]
fn m4_a_red_tag_is_left_out_named_with_the_run_and_the_scan_goes_on() {
    let mut w = World::new();
    two_tags(&mut w);
    let mut s = w.scan_args();
    s.ci_cmd = w
        .fake_gh("gh-red", Some("v0.0.7"), false)
        .to_string_lossy()
        .into_owned();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none(), "{r:?}");
    assert_eq!(r.entries, 3, "only the green v0.0.8: {r:?}");
    let note = r
        .notes
        .iter()
        .find(|n| n.contains("SKIPPED (CI not green)"))
        .expect("a SKIPPED note");
    assert!(note.contains("v0.0.7") && note.contains("run 9"), "{note}");
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("CI green") && n.contains("v0.0.8")),
        "{:?}",
        r.notes
    );
    let names = crates_in(&s.out);
    assert!(
        !names.is_empty() && names.iter().all(|n| n.ends_with("-0.0.8.crate")),
        "{names:?}"
    );
    // the call: exact repo, exact tag commit, push events
    let args = w.gh_args("gh-red");
    for t in ["v0.0.7", "v0.0.8"] {
        let want = format!(
            "api repos/owner/demo/actions/runs?head_sha={}&event=push&per_page=100",
            tag_commit(&w, t)
        );
        assert!(args.lines().any(|l| l == want), "{want} not in\n{args}");
    }
}

#[test]
fn m4_a_gh_that_fails_leaves_the_tag_out() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let mut s = w.scan_args();
    s.ci_cmd = w
        .fake_gh("gh-boom", None, true)
        .to_string_lossy()
        .into_owned();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none() && r.entries == 0, "{r:?}");
    assert_eq!(crates_in(&s.out), Vec::<String>::new());
    let note = r
        .notes
        .iter()
        .find(|n| n.contains("SKIPPED (CI not green)"))
        .expect("a SKIPPED note");
    assert!(
        note.contains("runs not readable") && note.contains("boom"),
        "{note}"
    );
}

#[test]
fn a_green_fake_enters_the_tag() {
    let mut w = World::new();
    w.release("0.0.7", 42);
    let s = w.scan_args();
    let r = scan(&s).unwrap();
    assert!(r.error.is_none() && r.entries == 3, "{r:?}");
    assert_eq!(w.gh_args("gh-ok").lines().count(), 1);
}
