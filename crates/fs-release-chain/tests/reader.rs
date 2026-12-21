//! Pattern: Arrange-Act-Assert (each layer of the GitHub reader alone, over a scripted fake source; the rules of the advisor row).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use fs_release_chain::outcome::Stop;
use fs_release_chain::reader::{
    summary, Answer, Cached, Counted, Gated, ReaderProfile, Request, Source, Via, Wall,
};

struct Fixed(Cell<u64>);
impl Wall for Fixed {
    fn secs(&self) -> u64 {
        self.0.get()
    }
}

/// Scripted answers; remembers the `If-None-Match` of every call.
#[derive(Default)]
struct Fake {
    answers: RefCell<VecDeque<Answer>>,
    calls: Cell<u32>,
    etags: RefCell<Vec<Option<String>>>,
}
impl Source for &Fake {
    fn get(&self, _r: &Request, etag: Option<&str>) -> Result<Answer, Stop> {
        self.calls.set(self.calls.get() + 1);
        self.etags.borrow_mut().push(etag.map(str::to_owned));
        Ok(self
            .answers
            .borrow_mut()
            .pop_front()
            .expect("a scripted answer"))
    }
}

fn ok(body: &str, etag: &str, remaining: u32) -> Answer {
    Answer {
        status: 200,
        etag: Some(etag.into()),
        body: body.into(),
        remaining: Some(remaining),
        reset: Some(10_000),
        ..Answer::default()
    }
}
fn not_modified() -> Answer {
    Answer {
        status: 304,
        remaining: Some(900),
        reset: Some(10_000),
        ..Answer::default()
    }
}

const RUNS: &str =
    "repos/o/n/actions/runs?head_sha=0123456789abcdef0123456789abcdef01234567&per_page=100";
const FINISHED: &str = r#"{"workflow_runs":[{"status":"completed","conclusion":"success"}]}"#;
const RUNNING: &str = r#"{"workflow_runs":[{"status":"in_progress","conclusion":null}]}"#;

fn profile() -> ReaderProfile {
    ReaderProfile::standard()
}

#[test]
fn the_shipped_profile_parses_and_holds_every_number() {
    let p = profile();
    assert!(p.floor > 0 && p.cache_finished > p.cache_running && p.wait_interval > 0);
}

#[test]
fn a_finished_run_list_is_kept_long_a_running_one_short_and_expiry_revalidates() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(1_000)), Fake::default());
    fake.answers.borrow_mut().extend([
        ok(RUNNING, "\"r1\"", 900),
        not_modified(),
        ok(RUNNING, "\"r2\"", 899),
    ]);
    let cached = Cached {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    let req = Request::of(RUNS);
    assert_eq!(cached.get(&req, None).unwrap().via, Via::Network);
    assert_eq!(
        cached.get(&req, None).unwrap().via,
        Via::Hit,
        "inside the running time"
    );
    wall.0.set(1_000 + p.cache_running + 1);
    let a = cached.get(&req, None).unwrap();
    assert_eq!(
        (a.via, a.status, a.body.as_str()),
        (Via::Revalidated, 200, RUNNING),
        "a 304 gives the held body"
    );
    assert_eq!(
        fake.etags.borrow()[1].as_deref(),
        Some("\"r1\""),
        "the second real call was conditional"
    );
    assert_eq!(fake.calls.get(), 2);
}

#[test]
fn a_finished_list_stays_a_hit_long_after_a_running_one_would_have_expired() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(1_000)), Fake::default());
    fake.answers
        .borrow_mut()
        .push_back(ok(FINISHED, "\"f\"", 900));
    let cached = Cached {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    let req = Request::of(RUNS);
    cached.get(&req, None).unwrap();
    wall.0.set(1_000 + p.cache_running * 10);
    assert_eq!(cached.get(&req, None).unwrap().via, Via::Hit);
    assert_eq!(fake.calls.get(), 1);
}

#[test]
fn a_fresh_request_is_never_served_from_the_cache_without_a_conditional_call() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(1_000)), Fake::default());
    fake.answers
        .borrow_mut()
        .extend([ok("head-a", "\"h\"", 900), not_modified()]);
    let cached = Cached {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    let path = "repos/o/n/git/ref/heads/main";
    cached.get(&Request::of(path), None).unwrap();
    let a = cached.get(&Request::fresh(path), None).unwrap();
    assert_eq!(
        a.via,
        Via::Revalidated,
        "the head was confirmed by GitHub (304), not taken from the cache"
    );
    assert_eq!(fake.etags.borrow()[1].as_deref(), Some("\"h\""));
}

#[test]
fn the_cache_is_keyed_by_the_full_path_so_two_heads_never_mix() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(1_000)), Fake::default());
    fake.answers
        .borrow_mut()
        .extend([ok("A", "\"a\"", 900), ok("B", "\"b\"", 899)]);
    let cached = Cached {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    let a = cached
        .get(
            &Request::of("repos/o/n/actions/runs?head_sha=aaaaaaaa1"),
            None,
        )
        .unwrap();
    let b = cached
        .get(
            &Request::of("repos/o/n/actions/runs?head_sha=aaaaaaaa2"),
            None,
        )
        .unwrap();
    assert_eq!((a.body.as_str(), b.body.as_str()), ("A", "B"));
}

#[test]
fn below_the_floor_a_real_call_is_delayed_with_retry_after_but_a_cache_hit_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(9_000)), Fake::default());
    fake.answers
        .borrow_mut()
        .extend([ok(FINISHED, "\"f\"", 10), ok("x", "\"x\"", 9)]);
    let gated = Gated {
        inner: &fake,
        dir: dir.path().join("g"),
        profile: &p,
        wall: &wall,
    };
    let cached = Cached {
        inner: gated,
        dir: dir.path().join("c"),
        profile: &p,
        wall: &wall,
    };
    let req = Request::of(RUNS);
    cached.get(&req, None).unwrap(); // the answer tells: 10 left, below the floor
    assert_eq!(
        cached.get(&req, None).unwrap().via,
        Via::Hit,
        "a hit costs nothing and is never gated"
    );
    let err = cached
        .get(&Request::of("repos/o/n/releases/tags/v1"), None)
        .expect_err("delayed");
    assert!(format!("{err:?}").contains("retry-after=1000"), "{err:?}");
    assert_eq!(fake.calls.get(), 1, "no second real call went out");
}

#[test]
fn the_rate_limit_read_is_free_even_below_the_floor() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(9_000)), Fake::default());
    fake.answers
        .borrow_mut()
        .extend([ok("a", "\"a\"", 1), ok("{}", "\"r\"", 1)]);
    let gated = Gated {
        inner: &fake,
        dir: dir.path().to_path_buf(),
        profile: &p,
        wall: &wall,
    };
    gated.get(&Request::of("repos/o/n/x"), None).unwrap();
    assert!(gated.get(&Request::of("rate_limit"), None).is_ok());
}

#[test]
fn every_ask_is_counted_hit_network_and_refused_and_no_secret_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let (p, wall, fake) = (profile(), Fixed(Cell::new(7_200)), Fake::default());
    fake.answers
        .borrow_mut()
        .extend([ok(FINISHED, "\"f\"", 5), ok("t", "\"t\"", 5)]);
    let gated = Gated {
        inner: &fake,
        dir: dir.path().join("g"),
        profile: &p,
        wall: &wall,
    };
    let cached = Cached {
        inner: gated,
        dir: dir.path().join("c"),
        profile: &p,
        wall: &wall,
    };
    let counted = Counted {
        inner: cached,
        dir: dir.path().join("n"),
        session: "c2".into(),
        wall: &wall,
    };
    counted.get(&Request::of(RUNS), None).unwrap();
    counted.get(&Request::of(RUNS), None).unwrap();
    let _ = counted.get(
        &Request::of("repos/o/n/releases?access_token=ghp_FAKE"),
        None,
    );
    let lines = summary(&dir.path().join("n"), 2);
    assert!(lines.contains(&"c2 o/n network 1".to_owned()), "{lines:?}");
    assert!(lines.contains(&"c2 o/n hit 1".to_owned()), "{lines:?}");
    assert!(
        lines.iter().any(|l| l.contains("none")),
        "the refusal is counted: {lines:?}"
    );
    for entry in std::fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
    {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        assert!(
            !text.contains("ghp_FAKE") && !text.to_lowercase().contains("authorization"),
            "{:?}",
            entry.path()
        );
    }
}

#[test]
fn the_output_of_gh_api_include_is_split_into_status_headers_and_body() {
    let text = "HTTP/2.0 200 OK\r\nEtag: W/\"abc\"\r\nX-Ratelimit-Remaining: 4321\r\nX-Ratelimit-Reset: 1766300000\r\nContent-Type: application/json\r\n\r\n{\"a\":1}";
    let a = fs_release_chain::reader::parse_http(text).expect("parsed");
    assert_eq!(
        (a.status, a.remaining, a.reset),
        (200, Some(4321), Some(1_766_300_000))
    );
    assert_eq!(
        (a.etag.as_deref(), a.body.as_str()),
        (Some("W/\"abc\""), "{\"a\":1}")
    );
    let b = fs_release_chain::reader::parse_http("HTTP/2.0 304 Not Modified\n\n").expect("parsed");
    assert_eq!(b.status, 304);
}
