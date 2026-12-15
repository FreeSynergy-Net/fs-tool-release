//! Pattern: Specification test (the `uses:` lines of the workflows name files that exist at their commit; the answer comes from a fixture, never from the network).
mod support;
use fs_blueprint::{check_source, Presence, RemoteFile, RemoteFiles, RepoView, Report, Rules};
use std::collections::BTreeMap;
use support::{FakeCatalog, FakeView, TASKS};

const SHA: &str = "6d7cf265e6ed5cc94e529a17d4bec5b60afcb494";
const CALLER: &str = ".github/workflows/release.yml";

/// Answers from a table of `repo/path@sha`; what is not in the table is absent. `down` makes every answer "unknown" (no network).
#[derive(Default)]
struct Fixture {
    present: Vec<String>,
    down: bool,
}

impl RemoteFiles for Fixture {
    fn presence(&self, f: &RemoteFile) -> Presence {
        if self.down {
            return Presence::Unknown("network unreachable".to_string());
        }
        if self
            .present
            .contains(&format!("{}/{}@{}", f.repo, f.path, f.sha))
        {
            Presence::Present
        } else {
            Presence::Absent
        }
    }
}

/// The standard fake repo plus one workflow file, asked through the fixture.
struct View {
    inner: FakeView,
    remote: Option<Fixture>,
}

impl RepoView for View {
    fn exists(&self, p: &str) -> bool {
        self.inner.exists(p)
    }
    fn covers_generated(&self, p: &str) -> bool {
        self.inner.covers_generated(p)
    }
    fn unowned_files(&self) -> Vec<String> {
        self.inner.unowned_files()
    }
    fn main_files(&self) -> Vec<String> {
        self.inner.main_files()
    }
    fn read(&self, p: &str) -> Option<String> {
        self.inner.read(p)
    }
    fn talk_exists(&self, p: &str) -> bool {
        self.inner.talk_exists(p)
    }
    fn workflow_files(&self) -> Vec<String> {
        self.inner
            .contents
            .keys()
            .filter(|k| k.starts_with(".github/workflows/"))
            .cloned()
            .collect()
    }
    fn remote_files(&self) -> Option<&dyn RemoteFiles> {
        self.remote.as_ref().map(|r| r as &dyn RemoteFiles)
    }
}

fn run(workflow: &str, remote: Option<Fixture>) -> Report {
    let mut inner = FakeView::standard().with_talk();
    inner.contents = BTreeMap::from([(CALLER.to_string(), workflow.to_string())]);
    inner.contents.insert(
        "catalog/settings.toml".to_string(),
        fs_blueprint::emit::settings::EMPTY.to_string(),
    );
    check_source(
        TASKS,
        &FakeCatalog,
        &View { inner, remote },
        &Rules::projekt(),
    )
}

fn present(path: &str) -> Fixture {
    Fixture {
        present: vec![format!("{path}@{SHA}")],
        down: false,
    }
}

fn flow(uses: &str) -> String {
    format!("name: x\njobs:\n  a:\n    uses: {uses}\n")
}

fn count(r: &Report, code: &str) -> usize {
    r.errors
        .iter()
        .chain(&r.warnings)
        .filter(|e| e.code == code)
        .count()
}

#[test]
fn an_existing_target_is_clean() {
    let w = flow(&format!(
        "FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@{SHA}"
    ));
    let r = run(
        &w,
        Some(present("fs-tool-release/.github/workflows/release.yml")),
    );
    assert_eq!(count(&r, "caller-target-missing"), 0, "{r:?}");
    assert_eq!(count(&r, "caller-target-unverified"), 0, "{r:?}");
}

#[test]
fn a_missing_target_names_repo_path_and_sha() {
    let w = flow(&format!(
        "FreeSynergy-Net/fs-tool-release/.github/recipes/release.yml@{SHA}"
    ));
    let r = run(
        &w,
        Some(present("fs-tool-release/.github/workflows/release.yml")),
    );
    let e = r
        .errors
        .iter()
        .find(|e| e.code == "caller-target-missing")
        .expect("an error");
    assert_eq!(e.param("repo"), Some("fs-tool-release"));
    assert_eq!(e.param("path"), Some(".github/recipes/release.yml"));
    assert_eq!(e.param("sha"), Some(SHA));
    assert!(e.conforms());
}

#[test]
fn local_other_owner_and_non_sha_uses_are_ignored() {
    let w = format!(
        "jobs:\n  a:\n    uses: ./.github/workflows/none.yml\n  b:\n    steps:\n      - uses: actions/checkout@{SHA}\n      - uses: FreeSynergy-Net/fs-tool-release/x/y.yml@v1\n      - uses: FreeSynergy-Net/fs-tool-release/x/z.yml@abc123\n      - uses: other-org/some-repo/x/y.yml@{SHA}\n"
    );
    let r = run(&w, Some(Fixture::default()));
    assert_eq!(count(&r, "caller-target-missing"), 0, "{r:?}");
    assert_eq!(count(&r, "caller-target-unverified"), 0, "{r:?}");
}

#[test]
fn nested_job_and_step_uses_are_found_and_counted_once_each() {
    let w = format!(
        "jobs:\n  a:\n    steps:\n      - uses: \"FreeSynergy-Net/r1/p/one.yml@{SHA}\" # why\n      - name: s\n        uses: FreeSynergy-Net/r2/p/two.yml@{SHA}\n  b:\n    uses: FreeSynergy-Net/r1/p/one.yml@{SHA}\n"
    );
    let r = run(&w, Some(Fixture::default()));
    assert_eq!(count(&r, "caller-target-missing"), 2, "{r:?}");
}

#[test]
fn an_action_folder_means_its_action_file() {
    let w = flow(&format!(
        "FreeSynergy-Net/fs-tool-release/actions/setup-rust@{SHA}"
    ));
    let ok = run(
        &w,
        Some(present("fs-tool-release/actions/setup-rust/action.yml")),
    );
    assert_eq!(count(&ok, "caller-target-missing"), 0, "{ok:?}");
    let bad = run(&w, Some(Fixture::default()));
    assert_eq!(count(&bad, "caller-target-missing"), 1, "{bad:?}");
}

#[test]
fn an_unreachable_network_is_a_warning_never_an_error_never_silent() {
    let w = flow(&format!(
        "FreeSynergy-Net/fs-tool-release/.github/workflows/release.yml@{SHA}"
    ));
    let r = run(
        &w,
        Some(Fixture {
            present: Vec::new(),
            down: true,
        }),
    );
    assert_eq!(count(&r, "caller-target-missing"), 0, "{r:?}");
    let warn = r
        .warnings
        .iter()
        .find(|e| e.code == "caller-target-unverified")
        .expect("a warning");
    assert_eq!(warn.param("cause"), Some("network unreachable"));
    assert!(warn.conforms());
}

#[test]
fn without_a_remote_source_nothing_is_asked() {
    let w = flow(&format!("FreeSynergy-Net/fs-tool-release/nope.yml@{SHA}"));
    let r = run(&w, None);
    assert_eq!(
        count(&r, "caller-target-missing") + count(&r, "caller-target-unverified"),
        0,
        "{r:?}"
    );
}
