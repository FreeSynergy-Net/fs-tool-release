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
    /// Newer completed runs (ids 20, 21, ...) that push the run of `publish_status` out of the newest page.
    pub newer_completed: u64,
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
            newer_completed: 0,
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
            let mut runs: Vec<(u64, String, &str)> =
                vec![(10, self.publish_status.into(), "https://gh/runs/10")];
            for n in 0..self.newer_completed {
                runs.push((20 + n, "completed".into(), "https://gh/runs/n"));
            }
            if self.dispatched.get() {
                runs.push((11, "queued".into(), "https://gh/runs/11"));
            }
            runs.sort_by_key(|r| std::cmp::Reverse(r.0));
            if let Some(want) = path.split("status=").nth(1) {
                let want = want.split('&').next().unwrap_or_default();
                runs.retain(|r| r.1 == want);
            }
            let page = path
                .split("per_page=")
                .nth(1)
                .and_then(|v| v.split('&').next())
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(usize::MAX);
            runs.truncate(page);
            let all: Vec<String> = runs
                .iter()
                .map(|(id, status, url)| {
                    format!(
                        r#"{{"id":{id},"status":"{status}","conclusion":"success","html_url":"{url}"}}"#
                    )
                })
                .collect();
            return (200, format!(r#"{{"workflow_runs":[{}]}}"#, all.join(",")));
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
