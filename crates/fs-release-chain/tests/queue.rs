//! Pattern: Arrange-Act-Assert (`fs-release-chain queue`: the jam of the CI runner pool is read before a push; a fake `gh` answers the run lists).

use std::io;

use fs_release_chain::queue::{age_text, epoch_of, report, summarize, QueueArgs, Row};
use fs_tool_sys::sys::{Cmd, Out, Runner};

/// Answers every `gh run list` with one scripted JSON text, or fails.
struct FakeGh(Result<String, String>);

impl Runner for FakeGh {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        assert_eq!(cmd.program, "gh");
        Ok(match &self.0 {
            Ok(body) => Out {
                code: 0,
                stdout: body.clone(),
                stderr: String::new(),
            },
            Err(why) => Out {
                code: 1,
                stdout: String::new(),
                stderr: why.clone(),
            },
        })
    }
}

const NOW: &str = "2026-12-28T10:00:00Z";

fn run(id: u64, status: &str, branch: &str, name: &str, created: &str) -> String {
    format!(
        r#"{{"databaseId":{id},"status":"{status}","headBranch":"{branch}","name":"{name}","createdAt":"{created}"}}"#
    )
}

fn args(repos: &[&str], limit: usize, mine: &[&str]) -> QueueArgs {
    QueueArgs {
        repos: repos.iter().map(|r| (*r).to_owned()).collect(),
        limit,
        mine: mine.iter().map(|m| (*m).to_owned()).collect(),
    }
}

fn now() -> u64 {
    epoch_of(NOW).unwrap()
}

#[test]
fn q_01_the_clock_text_is_read_to_the_second_and_any_other_shape_is_refused() {
    assert_eq!(epoch_of("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch_of("2026-12-28T10:00:00Z"), Some(1_798_452_000));
    assert_eq!(epoch_of("2024-02-29T12:00:01Z"), Some(1_709_208_001));
    for bad in [
        "",
        "2026-12-28",
        "2026-13-28T10:00:00Z",
        "2026-12-28 10:00:00Z",
        "2026-12-28T10:00:00+01:00",
    ] {
        assert_eq!(epoch_of(bad), None, "{bad}");
    }
    assert_eq!(age_text(59), "59s");
    assert_eq!(age_text(720), "12m");
    assert_eq!(age_text(7200), "2h");
}

#[test]
fn q_02_a_jam_above_the_limit_is_red_and_names_the_oldest_queued_run() {
    let body = format!(
        "[{},{},{},{}]",
        run(1, "queued", "unreviewed/a", "lint", "2026-12-28T09:48:00Z"),
        run(2, "queued", "unreviewed/b", "lint", "2026-12-28T09:58:00Z"),
        run(
            3,
            "in_progress",
            "unreviewed/a",
            "branch-ci",
            "2026-12-28T09:59:00Z"
        ),
        run(4, "completed", "main", "lint", "2026-12-28T08:00:00Z"),
    );
    let (text, code) = report(
        &FakeGh(Ok(body)),
        now(),
        &args(&["fs-tool-release"], 1, &[]),
    );
    assert_eq!(code, 1, "{text}");
    assert!(
        text.contains("FreeSynergy-Net/fs-tool-release: 2 queued, 1 running, oldest queued 12m"),
        "{text}"
    );
    assert!(text.contains("unreviewed/a: 1 queued, 1 running"), "{text}");
    assert!(
        text.contains("RED queue: FreeSynergy-Net/fs-tool-release: 2 queued, limit 1"),
        "{text}"
    );
    assert!(
        !text.contains("main:"),
        "a completed run is not in the jam: {text}"
    );
}

#[test]
fn q_03_within_the_limit_is_done_and_exit_zero() {
    let body = format!(
        "[{}]",
        run(1, "queued", "main", "lint", "2026-12-28T09:59:30Z")
    );
    let (text, code) = report(
        &FakeGh(Ok(body)),
        now(),
        &args(&["FreeSynergy-Net/fs-tool-release"], 10, &[]),
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("DONE queue: every repo is within 10 queued runs"),
        "{text}"
    );
    let (empty, code) = report(
        &FakeGh(Ok("[]".into())),
        now(),
        &args(&["fs-tool-release"], 10, &[]),
    );
    assert_eq!(code, 0, "{empty}");
    assert!(
        empty.contains("0 queued, 0 running, oldest queued none"),
        "{empty}"
    );
}

#[test]
fn q_04_own_branches_are_named_and_a_superseded_run_is_to_cancel() {
    let rows: Vec<Row> = serde_json::from_str(&format!(
        "[{},{},{}]",
        run(
            10,
            "queued",
            "unreviewed/mine-x",
            "lint",
            "2026-12-28T09:30:00Z"
        ),
        run(
            11,
            "queued",
            "unreviewed/mine-x",
            "lint",
            "2026-12-28T09:50:00Z"
        ),
        run(
            12,
            "queued",
            "unreviewed/other",
            "lint",
            "2026-12-28T09:51:00Z"
        ),
    ))
    .unwrap();
    let s = summarize(&rows, now(), &["unreviewed/mine-".to_owned()]);
    let text = s.lines.join("\n");
    assert!(
        text.contains("mine: 10 unreviewed/mine-x lint queued 30m"),
        "{text}"
    );
    assert!(
        text.contains("mine: 11 unreviewed/mine-x lint queued 10m"),
        "{text}"
    );
    assert!(!text.contains("mine: 12"), "{text}");
    assert!(
        text.contains("superseded, cancel: 10 unreviewed/mine-x lint"),
        "{text}"
    );
    assert!(
        !text.contains("cancel: 11") && !text.contains("cancel: 12"),
        "{text}"
    );
}

#[test]
fn q_05_a_failing_gh_a_wrong_answer_and_a_wrong_name_are_red_with_the_reason() {
    let (text, code) = report(
        &FakeGh(Err("HTTP 403: rate limit".into())),
        now(),
        &args(&["fs-tool-release"], 10, &[]),
    );
    assert_eq!(code, 1);
    assert!(
        text.contains("RED queue: gh run list FreeSynergy-Net/fs-tool-release: HTTP 403"),
        "{text}"
    );
    let (text, code) = report(
        &FakeGh(Ok("{}".into())),
        now(),
        &args(&["fs-tool-release"], 10, &[]),
    );
    assert_eq!(code, 1);
    assert!(text.contains("not the expected JSON"), "{text}");
    let (text, code) = report(
        &FakeGh(Ok("[]".into())),
        now(),
        &args(&["bad name!"], 10, &[]),
    );
    assert_eq!(code, 1);
    assert!(text.contains("RED queue: bad name!"), "{text}");
}
