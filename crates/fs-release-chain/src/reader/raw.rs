//! The raw source: one `gh api --include` call, parsed into an [`Answer`].
//!
//! Pattern: Adapter (the `gh` command line behind the [`Source`] trait; the only place of the reader that knows its flags and the shape of the headers).

use crate::reader::{Answer, Request, Source};
use fs_tool_sys::outcome::Stop;
use fs_tool_sys::sys::{Cmd, Runner};

/// Reads through `gh api`.
pub struct RawGh<'a> {
    pub runner: &'a dyn Runner,
}

impl Source for RawGh<'_> {
    fn get(&self, request: &Request, etag: Option<&str>) -> Result<Answer, Stop> {
        let mut args = vec!["api".to_owned(), "--include".to_owned()];
        if let Some(tag) = etag {
            args.push("-H".into());
            args.push(format!("If-None-Match: {tag}"));
        }
        args.push(request.path.clone());
        let out = self
            .runner
            .run(&Cmd {
                program: "gh".into(),
                args,
                ..Cmd::default()
            })
            .map_err(|e| Stop::red(format!("gh api: cannot start ({e})")))?;
        parse(&out.stdout).ok_or_else(|| {
            Stop::red(format!(
                "gh api {}: no HTTP answer ({})",
                request.path,
                out.stderr.lines().next().unwrap_or("")
            ))
        })
    }
}

/// Splits `gh api --include` output: the status line and the headers, an empty line, the body.
#[must_use]
pub fn parse(text: &str) -> Option<Answer> {
    let text = text.replace("\r\n", "\n");
    let (head, body) = text.split_once("\n\n").unwrap_or((text.as_str(), ""));
    let mut lines = head.lines();
    let status = lines
        .next()?
        .split_whitespace()
        .nth(1)?
        .parse::<u16>()
        .ok()?;
    let mut answer = Answer {
        status,
        body: body.to_owned(),
        ..Answer::default()
    };
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "etag" => answer.etag = Some(value.to_owned()),
            "x-ratelimit-remaining" => answer.remaining = value.parse().ok(),
            "x-ratelimit-reset" => answer.reset = value.parse().ok(),
            _ => {}
        }
    }
    Some(answer)
}
