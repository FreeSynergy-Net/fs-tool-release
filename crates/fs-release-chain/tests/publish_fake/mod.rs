//! Test support of the publish tests: a fake `gh` that answers `gh api --include <path>` from its fields and records every call.

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::io;

use base64::Engine;
use fs_release_chain::sys::{Cmd, Out, Runner};

pub const LIST: &str = "# comment\n\nfs-one\nfs-two\n";

pub struct FakeGh {
    pub list: String,
    pub publish_status: &'static str,
    pub sign_status: &'static str,
    pub sign_conclusion: &'static str,
    pub release_less: Option<&'static str>,
    pub release_error: Option<&'static str>,
    pub dispatched: Cell<bool>,
    pub calls: RefCell<Vec<Vec<String>>>,
}

impl FakeGh {
    pub fn new() -> FakeGh {
        FakeGh {
            list: LIST.into(),
            publish_status: "completed",
            sign_status: "completed",
            sign_conclusion: "success",
            release_less: None,
            release_error: None,
            dispatched: Cell::new(false),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn body(&self, path: &str) -> (u16, String) {
        if path.contains("contents/data/rpm-repos.txt") {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&self.list);
            return (200, format!(r#"{{"content":"{b64}"}}"#));
        }
        if path.contains("workflows/publish.yml/runs") {
            let old = format!(
                r#"{{"id":10,"status":"{}","conclusion":"success","html_url":"https://gh/runs/10"}}"#,
                self.publish_status
            );
            let new =
                r#"{"id":11,"status":"queued","conclusion":null,"html_url":"https://gh/runs/11"}"#;
            let all = if self.dispatched.get() {
                format!("{new},{old}")
            } else {
                old
            };
            return (200, format!(r#"{{"workflow_runs":[{all}]}}"#));
        }
        if path.contains("workflows/sign.yml/runs") {
            return (
                200,
                format!(
                    r#"{{"workflow_runs":[{{"id":5,"status":"{}","conclusion":"{}","html_url":"https://gh/sign/5"}}]}}"#,
                    self.sign_status, self.sign_conclusion
                ),
            );
        }
        if path.contains("/releases?") {
            if self
                .release_error
                .is_some_and(|r| path.contains(&format!("/{r}/")))
            {
                return (500, "{}".into());
            }
            let none = self
                .release_less
                .is_some_and(|r| path.contains(&format!("/{r}/")));
            return (
                200,
                if none {
                    "[]".into()
                } else {
                    r#"[{"draft":false}]"#.into()
                },
            );
        }
        (404, "{}".into())
    }
}

impl Runner for FakeGh {
    fn run(&self, cmd: &Cmd) -> io::Result<Out> {
        self.calls.borrow_mut().push(cmd.args.clone());
        if cmd.args.first().map(String::as_str) == Some("workflow") {
            self.dispatched.set(true);
            return Ok(Out::default());
        }
        let path = cmd.args.last().cloned().unwrap_or_default();
        let (status, body) = self.body(&path);
        Ok(Out {
            code: 0,
            stdout: format!(
                "HTTP/2.0 {status} X\nEtag: \"e\"\nX-Ratelimit-Remaining: 4000\nX-Ratelimit-Reset: 9999999999\n\n{body}"
            ),
            stderr: String::new(),
        })
    }
}
