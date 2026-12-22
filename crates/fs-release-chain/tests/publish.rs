//! Pattern: Arrange-Act-Assert (the publish command against a fake `gh`: facts through the real reader, the one dispatch asserted as a command).

use std::io;
use std::path::Path;

use fs_release_chain::publish::{
    dispatch_command, execute, Dispatch, Facts, Inputs, KeyRef, RepoList, RepoName, Report,
    Settings,
};
use fs_release_chain::reader::{ReaderProfile, SystemWall};
use fs_release_chain::status::words::Words;
use fs_release_chain::sys::{Cmd, FakeClock, Out, Runner};

mod publish_fake;
use publish_fake::FakeGh;

const KEY: &str = "1ff2e85094271fb0d5859c7f1fd6ae109fc678e6";

fn data(file: &str) -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../data")
            .join(file),
    )
    .unwrap()
}

/// Runs the publish against the fake and returns the report and the fake (for its calls).
fn publish(gh: FakeGh, dry_run: bool, key: &str) -> (Report, FakeGh, FakeClock) {
    let settings = Settings::parse(&data("publish.toml")).unwrap();
    let words = Words::parse(&data("publish-words.toml"), "en").unwrap();
    let work = tempfile::tempdir().unwrap();
    let (profile, wall, clock) = (ReaderProfile::standard(), SystemWall, FakeClock::default());
    let facts = Facts {
        runner: &gh,
        profile: &profile,
        wall: &wall,
        dir: work.path(),
        session: "t",
        words: &words,
    };
    let key_ref = KeyRef::parse(key).unwrap();
    let report = execute(&Inputs {
        settings: &settings,
        words: &words,
        key_ref: &key_ref,
        dry_run,
        facts: &facts,
        runner: &gh,
        clock: &clock,
    });
    (report, gh, clock)
}

fn dispatched_calls(gh: &FakeGh) -> usize {
    gh.calls
        .borrow()
        .iter()
        .filter(|c| c[0] == "workflow")
        .count()
}

#[test]
fn the_list_ignores_comments_and_blank_lines_and_refuses_a_bad_name() {
    let list = RepoList::parse("# c\n\n  fs-a  \nfs-b\nfs-a\n").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list.joined(), "fs-a fs-b");
    assert_eq!(
        RepoList::parse("fs-a\nOwner/fs-b\n"),
        Err("Owner/fs-b".to_owned())
    );
    assert!(RepoName::parse("fs b").is_err());
    assert!(RepoName::parse("-fs").is_err());
}

#[test]
fn a_key_ref_is_exactly_forty_lower_case_hex_characters() {
    assert!(KeyRef::parse(KEY).is_ok());
    assert!(KeyRef::parse("1FF2E85094271FBD5859C7F1FD6AE109FC678E6A").is_err());
    assert!(KeyRef::parse("1ff2e85").is_err());
    assert!(KeyRef::parse(&format!("{KEY}0")).is_err());
}

#[test]
fn a_run_in_flight_older_than_the_newest_page_still_halts() {
    let mut gh = FakeGh::new();
    gh.publish_status = "in_progress";
    gh.newer_completed = 8;
    let (report, gh, _) = publish(gh, false, KEY);
    assert_eq!(report.code(), 10, "{}", report.line());
    assert!(report.line().contains("https://gh/runs/10"));
    assert_eq!(dispatched_calls(&gh), 0);
}

#[test]
fn a_publish_run_in_flight_halts_with_its_url_and_dispatches_nothing() {
    let mut gh = FakeGh::new();
    gh.publish_status = "in_progress";
    let (report, gh, _) = publish(gh, false, KEY);
    assert_eq!(report.code(), 10);
    assert!(report.line().starts_with("HALT "), "{}", report.line());
    assert!(report.line().contains("https://gh/runs/10"));
    assert_eq!(dispatched_calls(&gh), 0);
}

#[test]
fn a_catalog_signing_in_progress_halts() {
    let mut gh = FakeGh::new();
    gh.sign_status = "in_progress";
    let (report, gh, _) = publish(gh, false, KEY);
    assert_eq!(report.code(), 10);
    assert!(report.line().contains("signed"), "{}", report.line());
    assert_eq!(dispatched_calls(&gh), 0);
}

#[test]
fn a_failed_catalog_signing_is_refused() {
    let mut gh = FakeGh::new();
    gh.sign_conclusion = "failure";
    let (report, gh, _) = publish(gh, false, KEY);
    assert_eq!(report.code(), 1);
    assert!(report.line().starts_with("RED "));
    assert_eq!(dispatched_calls(&gh), 0);
}

#[test]
fn a_repo_without_a_release_is_refused_by_name() {
    let mut gh = FakeGh::new();
    gh.release_less = Some("fs-two");
    let (report, gh, _) = publish(gh, false, KEY);
    assert_eq!(report.code(), 1);
    assert!(report.line().contains("fs-two"), "{}", report.line());
    assert_eq!(dispatched_calls(&gh), 0);
}

#[test]
fn an_unreadable_release_is_unknown_and_not_taken_as_no_release() {
    let mut gh = FakeGh::new();
    gh.release_error = Some("fs-one");
    let (report, _, _) = publish(gh, false, KEY);
    assert_eq!(report.code(), 1);
    assert!(report.line().contains("cannot tell"), "{}", report.line());
}

#[test]
fn a_dry_run_dispatches_nothing_and_says_what_it_would_do() {
    let (report, gh, _) = publish(FakeGh::new(), true, KEY);
    assert_eq!(report.code(), 0);
    let line = report.line();
    assert!(line.starts_with("DRY-RUN "), "{line}");
    assert!(
        line.contains("2 repos")
            && line.contains(KEY)
            && line.contains("gh workflow run publish.yml"),
        "{line}"
    );
    assert_eq!(dispatched_calls(&gh), 0);
}

#[test]
fn a_real_run_builds_exactly_the_dispatch_command_and_reports_the_new_run() {
    let (report, gh, _) = publish(FakeGh::new(), false, KEY);
    assert_eq!(report.line(), "DISPATCHED https://gh/runs/11");
    assert_eq!(report.code(), 0);
    let calls = gh.calls.borrow();
    let write: Vec<_> = calls.iter().filter(|c| c[0] == "workflow").collect();
    assert_eq!(write.len(), 1);
    let expected = format!(
        "workflow run publish.yml -R FreeSynergy-Net/Repository --ref main -f repos=fs-one fs-two -f key_ref={KEY} -f deploy=true"
    );
    assert_eq!(write[0].join(" "), expected);
    assert_eq!(write[0].len(), 13, "the repos value is ONE argument");
}

#[test]
fn the_dispatch_command_is_built_from_data() {
    let settings = Settings::parse(&data("publish.toml")).unwrap();
    let list = RepoList::parse("fs-x\n").unwrap();
    let key = KeyRef::parse(KEY).unwrap();
    let cmd = dispatch_command(&Dispatch {
        settings: &settings,
        list: &list,
        key_ref: &key,
    });
    assert_eq!(cmd.program, "gh");
    assert_eq!(cmd.args[..3], ["workflow", "run", "publish.yml"]);
}

#[test]
fn the_command_never_approves_a_gate_or_reads_deployments() {
    let (_, ok, _) = publish(FakeGh::new(), false, KEY);
    let mut busy = FakeGh::new();
    busy.publish_status = "waiting";
    let (_, waiting, _) = publish(busy, false, KEY);
    for gh in [ok, waiting] {
        for call in gh.calls.borrow().iter() {
            let line = call.join(" ");
            assert!(
                !line.contains("approve") && !line.contains("pending_deployments"),
                "{line}"
            );
        }
    }
}

#[test]
fn a_run_that_does_not_show_up_is_reported_with_the_page_of_the_workflow() {
    struct Hidden(FakeGh);
    impl Runner for Hidden {
        fn run(&self, cmd: &Cmd) -> io::Result<Out> {
            let out = self.0.run(cmd)?;
            self.0.dispatched.set(false);
            Ok(out)
        }
    }
    let hidden = Hidden(FakeGh::new());
    let settings = Settings::parse(&data("publish.toml")).unwrap();
    let words = Words::parse(&data("publish-words.toml"), "en").unwrap();
    let work = tempfile::tempdir().unwrap();
    let (profile, wall, clock) = (ReaderProfile::standard(), SystemWall, FakeClock::default());
    let facts = Facts {
        runner: &hidden,
        profile: &profile,
        wall: &wall,
        dir: work.path(),
        session: "t",
        words: &words,
    };
    let key_ref = KeyRef::parse(KEY).unwrap();
    let report = execute(&Inputs {
        settings: &settings,
        words: &words,
        key_ref: &key_ref,
        dry_run: false,
        facts: &facts,
        runner: &hidden,
        clock: &clock,
    });
    assert!(report.line().starts_with("DISPATCHED https://github.com/FreeSynergy-Net/Repository/actions/workflows/publish.yml"), "{}", report.line());
    assert!(clock.slept() > std::time::Duration::ZERO);
}
