//! Pattern: Arrange-Act-Assert (`run-gates`: the shadow diff of two synthetic outputs, the report texts, the ported fact readers).

use fs_tool_ci::run_gates::checkout::{floor_of, is_rust_file, msrv_of};
use fs_tool_ci::run_gates::diff::{differences, mask_pid, read_printed};
use fs_tool_ci::run_gates::report::{
    check_again, finding_lines, findings_text, safe_branch, timing_table,
};
use fs_tool_ci::run_gates::runner::{
    finding_line, nextest_seconds, skip_line, Collected, StepRecord,
};
use fs_tool_ci::run_gates::selection::profile_name_ok;
use fs_tool_ci::run_gates::subject::version_less;

const OLD: &str = "gates: rustc 1.99.1\ngate identity: rc=0\ngate fmt: rc=1\ngate test-picture: SKIPPED (profile picture not defined)\ngate clippy: rc=0\ngate guard: rc=1\ngates-finding: fmt|style|1|cargo fmt --check\ngates-finding: guard|error|1|gates_guard_compare /g/snap.4711 /g/snap.4711.end\n";
const NEW: &str = "gate identity: rc=0\ngates-skip: data-mode: not this repo kind\ngate fmt: rc=0\ngate clippy: rc=0\ngate lock: rc=0\ngate guard: rc=1\ngates-finding: guard|error|1|gates_guard_compare /g/snap.99 /g/snap.99.end\n";

#[test]
fn s1_the_shadow_reads_steps_and_findings_and_masks_the_snapshot_pid() {
    let old = read_printed(OLD);
    assert_eq!(
        old.steps
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<Vec<_>>(),
        ["identity", "fmt", "clippy", "guard"]
    );
    assert_eq!(
        old.findings[1],
        "guard|error|1|gates_guard_compare /g/snap.<pid> /g/snap.<pid>.end"
    );
    assert_eq!(mask_pid("snap.x snap.12.end"), "snap.x snap.<pid>.end");
}

#[test]
fn s2_every_difference_is_one_line_and_equal_runs_have_none() {
    let lines = differences(&read_printed(OLD), &read_printed(NEW), 1, 1);
    assert_eq!(
        lines,
        [
            "rc of fmt: old 1, new 0",
            "step only in the new run: lock (rc=0)",
            "finding only in the old run: fmt|style|1|cargo fmt --check",
        ]
    );
    assert_eq!(
        differences(&read_printed(OLD), &read_printed(OLD), 1, 1),
        Vec::<String>::new()
    );
    let swapped = "gate clippy: rc=0\ngate fmt: rc=0\n";
    let order = differences(
        &read_printed("gate fmt: rc=0\ngate clippy: rc=0\n"),
        &read_printed(swapped),
        0,
        1,
    );
    assert_eq!(
        order,
        [
            "step order: old fmt,clippy, new clippy,fmt",
            "rc of the run: old 0, new 1"
        ]
    );
    let twice = differences(
        &read_printed("gate test-time: rc=0\ngate test-time: rc=1\n"),
        &read_printed("gate test-time: rc=0\n"),
        1,
        1,
    );
    assert_eq!(twice, ["step only in the old run: test-time#2 (rc=1)"]);
}

#[test]
fn s3_finding_and_skip_lines_keep_the_format_of_gates_sh() {
    assert_eq!(
        finding_line("clippy", "lint", 101, "cargo clippy --workspace"),
        "clippy|lint|101|cargo clippy --workspace"
    );
    assert_eq!(
        skip_line("msrv", "no rustup"),
        "gates-skip: msrv: no rustup"
    );
    let collected = Collected {
        records: vec![
            StepRecord {
                name: "fmt".into(),
                rc: 1,
                seconds: 1.04,
                nextest_seconds: None,
            },
            StepRecord {
                name: "test".into(),
                rc: 0,
                seconds: 10.26,
                nextest_seconds: Some(7.0),
            },
        ],
        findings: vec!["fmt|style|1|cargo fmt --check".into()],
        skips: Vec::new(),
    };
    assert_eq!(
        finding_lines(&collected),
        ["gates-finding: fmt|style|1|cargo fmt --check"]
    );
    let table = timing_table(&collected.records);
    assert!(
        table.contains("| fmt | 1.0 | - |\n| test | 10.3 | 7.0 |\n| **sum of steps** | 11.3 | |"),
        "{table}"
    );
    let text = findings_text(
        "feature/x",
        "abc1234",
        &collected,
        &|_| "Diff in src/a.rs:3\nfine\n".into(),
        false,
    );
    assert!(
        text.starts_with("# Findings feature/x (abc1234)\n\n1 findings, 1 of 2 steps green"),
        "{text}"
    );
    assert!(text.contains("- [ ] **fmt** (severity style, rc 1): `cargo fmt --check`\n  - check again: cargo fmt --check\n  - first error lines: Diff in src/a.rs:3\n"), "{text}");
    assert_eq!(safe_branch("feature/x y"), "feature-x-y");
    assert_eq!(nextest_seconds("no summary"), None);
}

#[test]
fn s4_check_again_commands_name_only_plain_words() {
    assert_eq!(
        check_again("clippy", "  --> crates/fs-a/src/x.rs:1\n  --> crates/fs-a/src/y.rs:2\n  --> crates/b;rm/z.rs\n", true),
        ["cargo clippy -p fs-a --all-targets --all-features -- -D warnings -A deprecated -W clippy::pedantic"]
    );
    assert_eq!(
        check_again(
            "test",
            "error: test failed, to rerun pass `-p fs-a --lib`\n",
            false
        ),
        ["cargo test -p fs-a --lib --all-features --locked"]
    );
    assert_eq!(
        check_again("test-time", "", false),
        ["cargo test --workspace --all-features --locked --no-fail-fast"]
    );
    assert_eq!(
        check_again("lock", "", false),
        ["bash {SCRIPTS}/gates-lock.sh {ROOT}"]
    );
    assert_eq!(check_again("guard", "", false), Vec::<String>::new());
}

#[test]
fn s5_the_ported_fact_readers_read_as_gates_sh_does() {
    assert_eq!(
        msrv_of("[package]\nrust-version = \"1.90\"\n").as_deref(),
        Some("1.90")
    );
    assert_eq!(msrv_of("rust-version.workspace = true\n"), None);
    assert_eq!(
        msrv_of("rust-version = 1\n").as_deref(),
        Some("rust-version = 1")
    );
    assert_eq!(floor_of("# x\nfloor = \"1.95\"\n").as_deref(), Some("1.95"));
    assert!(is_rust_file("a/CARGO.TOML") && is_rust_file("build.rs") && is_rust_file("Cargo.lock"));
    assert!(!is_rust_file("a.rs/readme") && !is_rust_file("notes.rst"));
    assert!(profile_name_ok("picture") && !profile_name_ok("Picture") && !profile_name_ok("a b"));
    assert!(!profile_name_ok(&"a".repeat(33)) && profile_name_ok(&"a".repeat(32)));
    assert!(
        version_less("1.90", "1.95")
            && version_less("1.9", "1.10")
            && !version_less("1.95", "1.95")
    );
}
