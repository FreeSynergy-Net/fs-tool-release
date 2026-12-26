//! Pattern: Specification – the standing go of the strategy for automatic landing: the file `AUTO-PUSH-GO.toml`, one `[[go]] repo = "...", until = "<UTC>"` entry per repo, or `all = true` with an
//! `until` once the user confirmed a standing go. A missing, unparseable or expired file is a refusal: nothing lands without a go that is in force.

use serde::Deserialize;

/// The go file of the strategy.
pub const GO_FILE: &str = "/srv/FreeSynergy/.scratch/fable/release/AUTO-PUSH-GO.toml";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    #[serde(default)]
    repo: Option<String>,
    #[serde(default)]
    all: bool,
    /// The boxes of the go: the push of a branch and the fast-forward of `main` are on unless switched off, a tag is off unless switched on.
    push: Option<bool>,
    ff: Option<bool>,
    tag: Option<bool>,
    until: String,
}

/// What an entry of the go file may allow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Push,
    Ff,
    /// Needs the advisor's TAG row on the exact head besides this box.
    Tag,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    go: Vec<Entry>,
}

/// What the go file allows right now.
#[derive(Debug, Default)]
pub struct Go {
    repos: Vec<(String, i64, Boxes)>,
    all: Option<(i64, Boxes)>,
}

/// The ticked boxes of one entry.
#[derive(Debug, Clone, Copy)]
struct Boxes {
    push: bool,
    ff: bool,
    tag: bool,
}

impl Boxes {
    fn allows(self, a: Action) -> bool {
        match a {
            Action::Push => self.push,
            Action::Ff => self.ff,
            Action::Tag => self.tag,
        }
    }
}

/// Seconds since the epoch of `YYYY-MM-DDTHH:MM:SSZ` (UTC only; any other shape is refused).
///
/// # Errors
/// A text that is not exactly that shape.
pub fn utc_secs(text: &str) -> Result<i64, String> {
    let bad = || format!("`{text}` is not a UTC time like 2026-12-27T20:00:00Z");
    let bytes = text.as_bytes();
    let shape = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'Z'),
    ];
    if bytes.len() != 20 || shape.iter().any(|(at, c)| bytes[*at] != *c) {
        return Err(bad());
    }
    let number = |from: usize, to: usize| text[from..to].parse::<i64>().map_err(|_| bad());
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return Err(bad());
    }
    // days from civil (Howard Hinnant)
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    Ok(days * 86_400 + hour * 3600 + minute * 60 + second)
}

impl Go {
    /// Reads the file text.
    ///
    /// # Errors
    /// Text that is not TOML of the expected shape, an entry that names neither `repo` nor `all = true` (or both), or a bad `until`.
    pub fn parse(text: &str) -> Result<Go, String> {
        let file: File =
            toml::from_str(text).map_err(|e| format!("the go file does not parse: {e}"))?;
        let mut go = Go::default();
        for e in file.go {
            let until = utc_secs(&e.until)?;
            let boxes = Boxes {
                push: e.push.unwrap_or(true),
                ff: e.ff.unwrap_or(true),
                tag: e.tag.unwrap_or(false),
            };
            match (e.repo, e.all) {
                (Some(repo), false) if !repo.is_empty() => go.repos.push((repo, until, boxes)),
                (None, true) => {
                    go.all = Some(go.all.map_or((until, boxes), |o| {
                        if o.0 >= until {
                            o
                        } else {
                            (until, boxes)
                        }
                    }));
                }
                _ => {
                    return Err(
                        "a go entry names exactly one of `repo` and `all = true`".to_string()
                    )
                }
            }
        }
        Ok(go)
    }

    /// True when `repo` (name without owner) may get `action` at `now` (seconds since the epoch): an entry in force with that box ticked.
    #[must_use]
    pub fn permits(&self, repo: &str, action: Action, now: i64) -> bool {
        self.all.is_some_and(|(u, b)| now < u && b.allows(action))
            || self
                .repos
                .iter()
                .any(|(r, u, b)| r == repo && now < *u && b.allows(action))
    }
}
