//! Pattern: Arrange-Act-Assert with a mutant per rule (the own context fill of a session: whose file it is, when it counts, what is no answer).

use std::collections::BTreeMap;
use std::fs;
use std::time::{Duration, SystemTime};

use fs_tool_ci::read_context::{answer, find_pid, parse_line, Answer, Procs};

/// A table of processes: pid to (parent, command name).
struct Table(BTreeMap<u32, (u32, &'static str)>);

impl Procs for Table {
    fn parent(&self, pid: u32) -> Option<u32> {
        self.0.get(&pid).map(|p| p.0)
    }
    fn comm(&self, pid: u32) -> Option<String> {
        self.0.get(&pid).map(|p| p.1.to_string())
    }
}

/// claude(100) <- bash(101) <- a sandbox wrapper(102) <- the shell of a tool call(103) <- fs-ci(104)
fn wrapped() -> Table {
    Table(BTreeMap::from([
        (100, (1, "claude")),
        (101, (100, "bash")),
        (102, (101, "bwrap")),
        (103, (102, "bash")),
        (104, (103, "fs-ci")),
    ]))
}

fn folder(files: &[(&str, &str)]) -> tempfile::TempDir {
    let d = tempfile::Builder::new()
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    for (name, text) in files {
        fs::write(d.path().join(name), text).unwrap();
    }
    d
}

const LIMIT: Duration = Duration::from_secs(180);

#[test]
fn the_line_of_the_statusline_script_is_read() {
    assert_eq!(
        parse_line("34 % context  17:43  session 45853c92-08f1"),
        Some((34.0, "45853c92-08f1".to_string()))
    );
    assert_eq!(
        parse_line("57.5 % context  20:54  session x"),
        Some((57.5, "x".to_string()))
    );
    for bad in [
        "? % context  10:00  session x",
        "",
        "context",
        "120 % context  1  session x",
        "34 % context 17:43",
    ] {
        assert_eq!(parse_line(bad), None, "{bad}");
    }
}

#[test]
fn a_fresh_file_of_the_pid_is_the_answer() {
    let d = folder(&[("pid-100.txt", "34 % context  17:43  session mine\n")]);
    let got = answer(d.path(), 100, LIMIT, SystemTime::now());
    let Answer::Ok {
        percent,
        pid,
        session,
        ..
    } = got
    else {
        panic!("{got:?}")
    };
    assert_eq!((percent, pid, session.as_str()), (34.0, 100, "mine"));
}

// Mutant: an old file under a recycled pid is no answer.
#[test]
fn an_old_file_under_a_recycled_pid_is_unknown() {
    let d = folder(&[("pid-100.txt", "34 % context  17:43  session old\n")]);
    let later = SystemTime::now() + Duration::from_secs(3600);
    let got = answer(d.path(), 100, LIMIT, later);
    let Answer::Unknown { reason } = got else {
        panic!("{got:?}")
    };
    assert!(reason.contains("old"), "{reason}");
}

#[test]
fn a_missing_file_and_a_file_without_a_number_are_unknown() {
    let d = folder(&[("pid-7.txt", "? % context  10:00  session x\n")]);
    assert!(matches!(
        answer(d.path(), 8, LIMIT, SystemTime::now()),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        answer(d.path(), 7, LIMIT, SystemTime::now()),
        Answer::Unknown { .. }
    ));
}

// The wrapper shells between the tool call and claude do not hide the claude process.
#[test]
fn a_wrapper_shell_between_the_call_and_claude_still_finds_the_pid() {
    assert_eq!(find_pid(None, None, 104, "claude", &wrapped()), Ok(100));
}

// Mutant: no claude above this process is unknown, not the parent shell.
#[test]
fn no_claude_ancestor_gives_no_pid() {
    let t = Table(BTreeMap::from([(10, (1, "bash")), (11, (10, "fs-ci"))]));
    assert!(find_pid(None, None, 11, "claude", &t).is_err());
    let looped = Table(BTreeMap::from([(10, (11, "bash")), (11, (10, "bash"))]));
    assert!(
        find_pid(None, None, 10, "claude", &looped).is_err(),
        "a loop of parents ends the walk"
    );
}

#[test]
fn the_given_pid_comes_first_then_the_environment_then_the_walk() {
    let t = wrapped();
    assert_eq!(find_pid(Some(100), Some("101"), 104, "claude", &t), Ok(100));
    assert_eq!(find_pid(None, Some("100"), 104, "claude", &t), Ok(100));
    assert_eq!(
        find_pid(None, Some("not a number"), 104, "claude", &t),
        Ok(100)
    );
}

// Mutant: a pid from --pid or CLAUDE_PID that is no claude process is unknown, not trusted (a recycled or wrong pid).
#[test]
fn a_given_pid_that_names_no_claude_process_is_refused() {
    let t = wrapped();
    for (given, env) in [
        (Some(101), None),
        (Some(555), None),
        (None, Some("102")),
        (None, Some("999")),
    ] {
        let got = find_pid(given, env, 104, "claude", &t);
        let Err(reason) = got else { panic!("{got:?}") };
        assert!(reason.contains("names no process claude"), "{reason}");
    }
}

// A file dated in the future is unknown, not age 0.
#[test]
fn a_file_from_the_future_is_unknown() {
    let d = folder(&[("pid-100.txt", "34 % context  17:43  session s\n")]);
    let earlier = SystemTime::now() - Duration::from_secs(3600);
    let got = answer(d.path(), 100, LIMIT, earlier);
    let Answer::Unknown { reason } = got else {
        panic!("{got:?}")
    };
    assert!(reason.contains("future"), "{reason}");
}

// The 57 % / 34 % case: the file of another session sits next to the right one and is never read.
#[test]
fn the_file_of_another_session_is_never_read() {
    let d = folder(&[
        ("pid-100.txt", "34 % context  17:43  session mine\n"),
        (
            "b66b85f4-c642.txt",
            "57 % context  20:54  session b66b85f4-c642\n",
        ),
        ("pid-103.txt", "88 % context  17:43  session of-the-shell\n"),
    ]);
    let pid = find_pid(None, None, 104, "claude", &wrapped()).unwrap();
    let got = answer(d.path(), pid, LIMIT, SystemTime::now());
    let Answer::Ok {
        percent, session, ..
    } = got
    else {
        panic!("{got:?}")
    };
    assert_eq!((percent, session.as_str()), (34.0, "mine"));
}

#[test]
fn the_json_line_names_the_state() {
    let ok = Answer::Ok {
        percent: 34.0,
        pid: 100,
        session: "s".into(),
        age_seconds: 3,
    }
    .json();
    assert!(
        ok.contains("\"state\":\"ok\"") && ok.contains("\"percent\":34"),
        "{ok}"
    );
    let un = Answer::Unknown { reason: "r".into() }.json();
    assert!(
        un.contains("\"state\":\"unknown\"") && !un.contains("percent"),
        "{un}"
    );
}
