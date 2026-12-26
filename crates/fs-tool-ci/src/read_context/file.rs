//! Pattern: Specification (what a context file says and when it counts).

use std::path::Path;
use std::time::{Duration, SystemTime};

/// What the run answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// A fresh file with a number.
    Ok {
        percent: f64,
        pid: u32,
        session: String,
        age_seconds: u64,
    },
    /// No number can be named: the reason says why.
    Unknown { reason: String },
}

impl Answer {
    fn unknown(reason: impl Into<String>) -> Self {
        Self::Unknown {
            reason: reason.into(),
        }
    }

    /// The one JSON line of the answer.
    #[must_use]
    pub fn json(&self) -> String {
        match self {
            Self::Ok {
                percent,
                pid,
                session,
                age_seconds,
            } => serde_json::json!({"state": "ok", "percent": percent, "pid": pid, "session": session, "age_seconds": age_seconds}).to_string(),
            Self::Unknown { reason } => {
                serde_json::json!({"state": "unknown", "reason": reason}).to_string()
            }
        }
    }
}

/// `34 % context  17:43  session <id>` as the statusline script writes it: the number and the session id; `? % context` has no number.
#[must_use]
pub fn parse_line(text: &str) -> Option<(f64, String)> {
    let line = text.lines().next()?.trim();
    let (number, rest) = line.split_once('%')?;
    let percent: f64 = number.trim().parse().ok()?;
    if !(0.0..=100.0).contains(&percent) {
        return None;
    }
    let session = rest.split_once("session")?.1.trim().to_string();
    Some((percent, session))
}

/// The answer of the file `pid-<pid>.txt` in `dir`: unknown when it is missing, older than `stale`, or has no number.
#[must_use]
pub fn answer(dir: &Path, pid: u32, stale: Duration, now: SystemTime) -> Answer {
    let path = dir.join(format!("pid-{pid}.txt"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Answer::unknown(format!("no file {}", path.display()));
    };
    let Ok(modified) = std::fs::metadata(&path).and_then(|m| m.modified()) else {
        return Answer::unknown("the age of the file cannot be read");
    };
    let Ok(age) = now.duration_since(modified) else {
        return Answer::unknown("the file is dated in the future: the clock or the file is wrong");
    };
    if age > stale {
        return Answer::unknown(format!(
            "the file is {} s old (limit {} s): it may belong to an earlier process with this pid",
            age.as_secs(),
            stale.as_secs()
        ));
    }
    match parse_line(&text) {
        Some((percent, session)) => Answer::Ok {
            percent,
            pid,
            session,
            age_seconds: age.as_secs(),
        },
        None => Answer::unknown("the file has no number"),
    }
}
