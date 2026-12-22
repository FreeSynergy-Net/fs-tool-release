//! `platform-all`: one run over a list of repos; a crate the data names as `not-for` is shown as expected, a bug stays an error row,
//! NOT RUN is red; a bad list (unknown reason code, unlisted repo, duplicates) is refused. The shipped list parses.

use std::io;
use std::time::Duration;

use fs_release::platform_all::{all_repos, exit_code, table, RepoList, EMBEDDED};
use fs_release_chain::sys::{Cmd, FakeClock, Out, Runner};

/// Pattern: Test Double (rustc, the lock rule, cargo metadata and cargo of a repo with a good, an expected-bad and a bad crate; git clone makes the folder).
struct Fake {
    libdir: String,
}

impl Runner for Fake {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        let out = |code, stdout: &str, stderr: &str| {
            Ok(Out {
                code,
                stdout: stdout.into(),
                stderr: stderr.into(),
            })
        };
        let args: Vec<&str> = cmd.args.iter().map(String::as_str).collect();
        match (cmd.program.as_str(), args[0]) {
            ("rustc", _) => out(0, &self.libdir, ""),
            ("git", "clone") => {
                let dir = args.last().unwrap();
                if dir.contains("FreeSynergy-Net__gone") {
                    return out(128, "", "fatal: repository not found");
                }
                std::fs::create_dir_all(dir).unwrap();
                out(0, "", "")
            }
            ("cargo", "metadata") => out(
                0,
                r#"{"packages":[{"name":"good"},{"name":"server"},{"name":"bug"}]}"#,
                "",
            ),
            ("cargo", "check" | "clippy" | "test") => match args[2] {
                "server" => out(101, "", "error: This wasm target is unsupported by mio\n"),
                "bug" => out(
                    101,
                    "",
                    "src/lib.rs:3:1: error[E0432]: unresolved getrandom\n",
                ),
                _ => out(0, "", ""),
            },
            _ => out(0, "", ""),
        }
    }
}

const LIST: &str = r#"
[[repo]]
name = "FreeSynergy-Net/a"
[[repo]]
name = "FreeSynergy-Net/gone"
[[not-for]]
repo = "FreeSynergy-Net/a"
crate = "server"
target = "wasm32-unknown-unknown"
reason = "sockets: tokio net does not exist on wasm"
"#;

fn rows(list: &RepoList) -> Vec<(String, (String, fs_release::platform_check::Verdict))> {
    let dir = tempfile::tempdir().unwrap();
    let libs = tempfile::tempdir().unwrap();
    std::fs::write(libs.path().join("libcore-1.rlib"), "").unwrap();
    let fake = Fake {
        libdir: libs.path().display().to_string(),
    };
    all_repos(
        list,
        &fake,
        &FakeClock::default(),
        dir.path(),
        "wasm32-unknown-unknown",
        "check",
        Duration::from_secs(3600),
    )
}

#[test]
fn an_expected_crate_says_so_a_bug_stays_an_error_and_a_lost_repo_is_not_run() {
    let list = RepoList::parse(LIST).unwrap();
    let rows = rows(&list);
    let t = table(&list, "wasm32-unknown-unknown", "check", &rows);
    assert!(t.contains("| FreeSynergy-Net/a | good | green |\n"), "{t}");
    assert!(
        t.contains("| FreeSynergy-Net/a | server | expected: sockets: tokio net does not exist on wasm |\n"),
        "{t}"
    );
    assert!(
        t.contains(
            "| FreeSynergy-Net/a | bug | src/lib.rs:3:1: error[E0432]: unresolved getrandom |\n"
        ),
        "{t}"
    );
    assert!(
        t.contains("| FreeSynergy-Net/gone | (all crates) | NOT RUN: clone failed: fatal: repository not found |\n"),
        "{t}"
    );
    assert_eq!(
        exit_code(&rows),
        1,
        "a repo that could not be cloned is red"
    );
}

#[test]
fn compile_errors_alone_are_not_red() {
    let list =
        RepoList::parse(&LIST.replace("[[repo]]\nname = \"FreeSynergy-Net/gone\"\n", "")).unwrap();
    let rows = rows(&list);
    assert_eq!(rows.len(), 3);
    assert_eq!(exit_code(&rows), 0);
}

#[test]
fn a_bad_list_is_refused() {
    for (why, text) in [
        ("code", LIST.replace("sockets:", "whatever:")),
        (
            "line",
            LIST.replace("sockets: tokio net does not exist on wasm", "sockets: "),
        ),
        (
            "repo",
            LIST.replace(
                "repo = \"FreeSynergy-Net/a\"\ncrate",
                "repo = \"FreeSynergy-Net/zzz\"\ncrate",
            ),
        ),
        (
            "twice",
            format!("{LIST}\n[[repo]]\nname = \"FreeSynergy-Net/a\"\n"),
        ),
    ] {
        assert!(RepoList::parse(&text).is_err(), "{why}");
    }
}

#[test]
fn the_shipped_list_parses_and_names_its_reasons() {
    let list = RepoList::parse(EMBEDDED).unwrap();
    assert!(
        list.repos().len() > 50,
        "the starting list holds the repos of the first Linux run"
    );
}
