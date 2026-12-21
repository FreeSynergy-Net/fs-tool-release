//! Pattern: Object Mother (the scripted fake source and the fixed clock the reader tests share).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

use fs_release_chain::outcome::Stop;
use fs_release_chain::reader::{Answer, Request, Source, Wall};

pub struct Fixed(pub Cell<u64>);
impl Wall for Fixed {
    fn secs(&self) -> u64 {
        self.0.get()
    }
}

/// Scripted answers; remembers the `If-None-Match` of every call.
#[derive(Default)]
pub struct Fake {
    pub answers: RefCell<VecDeque<Answer>>,
    pub calls: Cell<u32>,
    pub etags: RefCell<Vec<Option<String>>>,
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

pub fn ok(body: &str, etag: &str, remaining: u32) -> Answer {
    Answer {
        status: 200,
        etag: Some(etag.into()),
        body: body.into(),
        remaining: Some(remaining),
        reset: Some(10_000),
        ..Answer::default()
    }
}
pub fn not_modified() -> Answer {
    Answer {
        status: 304,
        remaining: Some(900),
        reset: Some(10_000),
        ..Answer::default()
    }
}

pub const RUNS: &str =
    "repos/o/n/actions/runs?head_sha=0123456789abcdef0123456789abcdef01234567&per_page=100";
pub const FINISHED: &str = r#"{"workflow_runs":[{"status":"completed","conclusion":"success"}]}"#;
pub const RUNNING: &str = r#"{"workflow_runs":[{"status":"in_progress","conclusion":null}]}"#;
