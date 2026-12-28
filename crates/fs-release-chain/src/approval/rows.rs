//! Pattern: Value object – the verdict table (`| subject | sha cell | verdict | read |`) read into rows, and what one row
//! says: approves, withdraws, or nothing. Cells are split at unescaped `|`; only the first three count. A row that cannot be
//! read never approves; it withdraws whenever it can be read as one.

use crate::approval::verdict::is_full_sha;

/// What the verdict cell of a row says about its head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    Yes,
    /// Takes an earlier approval of the same commit away.
    No,
    Nothing,
}

/// One table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub subject: String,
    pub sha_cell: String,
    /// The verdict cell without markdown emphasis.
    pub verdict: String,
    /// Every cell after the subject, for a row whose columns have shifted.
    rest: Vec<String>,
}

/// Splits at `|` that is not escaped; `\|` becomes a literal `|`.
fn cells(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                if let (Some(last), Some(pipe)) = (all.last_mut(), chars.next()) {
                    last.push(pipe);
                }
            }
            '|' => all.push(String::new()),
            _ => {
                if let Some(last) = all.last_mut() {
                    last.push(c);
                }
            }
        }
    }
    all.iter().map(|c| c.trim().to_string()).collect()
}

fn plain(text: &str) -> String {
    text.replace(['*', '`'], "").trim().to_string()
}

/// The sha a word is, when the WHOLE word is one: 7 to 40 hex digits and then only punctuation (`)`, `:`, `,`, `...`). A branch word that only
/// looks like hex (`defaced`, `deadbeef-x`) is not a sha.
fn sha_word(word: &str) -> Option<&str> {
    let hex = hex_start(word);
    let rest = &word[hex.len()..];
    // At least one digit: an English word made of the letters a-f only (`defaced`) is not read as a sha. A real sha without a digit is refused
    // (fail closed: the row then has no range and the land step says so).
    ((7..=40).contains(&hex.len())
        && hex.chars().any(|c| c.is_ascii_digit())
        && !rest.chars().any(char::is_alphanumeric))
    .then_some(hex)
}

fn hex_start(text: &str) -> &str {
    let end = text
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(text.len());
    &text[..end]
}

impl Row {
    /// A table line with at least subject, sha cell and verdict.
    #[must_use]
    pub fn parse(line: &str) -> Option<Row> {
        let c = cells(line.trim().strip_prefix('|')?);
        if c.len() < 3 {
            return None;
        }
        Some(Row {
            subject: c[0].clone(),
            sha_cell: plain(&c[1]),
            verdict: plain(&c[2]),
            rest: c[1..].iter().map(|x| plain(x)).collect(),
        })
    }

    /// True when the subject names `repo` as a whole word (`fs-draw` is not in `fs-drawing`).
    #[must_use]
    pub fn about(&self, repo: &str) -> bool {
        let part = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        self.subject
            .to_ascii_lowercase()
            .split(|c| !part(c))
            .any(|w| w.eq_ignore_ascii_case(repo))
    }

    /// The full sha the sha cell starts with: the only head a row can approve.
    #[must_use]
    pub fn head(&self) -> Option<&str> {
        let first = hex_start(&self.sha_cell);
        is_full_sha(first).then_some(first)
    }

    /// True when this row takes an approval of `commit` away: a cell that names it as a head, followed by a refusing
    /// verdict (also in a row whose columns have shifted), or a `YES for .. NO for <it>`.
    #[must_use]
    pub fn withdraws(&self, commit: &str) -> bool {
        self.rest
            .windows(2)
            .any(|w| names_head(&w[0], commit) && says(&w[1], commit) == Says::No)
    }

    /// The advisor number of the agreed marker `[by AdvisorN]` as the FIRST token of the cell after the verdict (cell 4 of the row), nowhere else; `None` for a
    /// row without it. The one author mark of every advisor row (the same one the pipe row gate counts).
    #[must_use]
    pub fn marker(&self) -> Option<String> {
        let cell = self.rest.get(2)?.trim_start();
        let after = cell.strip_prefix("[by ")?;
        let word = after.split(']').next()?.trim();
        let digits = word
            .strip_prefix("Advisor")
            .or_else(|| word.strip_prefix("advisor"))?;
        (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
            .then(|| digits.to_string())
    }

    /// The cell after the verdict (the notes: the author mark and what the advisor says), when the row has one.
    #[must_use]
    pub fn notes(&self) -> Option<&str> {
        self.rest.get(2).map(String::as_str)
    }

    /// `N commits on <base>` in the sha cell, when it is written so; words before the sha (`main`, `origin/main`, `tool main`) are skipped.
    #[must_use]
    pub fn range(&self) -> Option<(usize, &str)> {
        let words: Vec<&str> = self.sha_cell.split_whitespace().collect();
        let at = words.iter().position(|w| w.starts_with("commit"))?;
        let count = words.get(at.checked_sub(1)?)?.trim_start_matches('(');
        let mut after = words[at + 1..].iter();
        if *after.next()? != "on" {
            return None;
        }
        // The base is the first word that IS a sha (see `sha_word`): words before it (`main`, `origin/main`, `tool main`, a repo name or a
        // branch) are skipped.
        let base = after.find_map(|w| sha_word(w))?;
        Some((count.parse().ok()?, base))
    }

    /// What the verdict cell says about `head`.
    #[must_use]
    pub fn says(&self, head: &str) -> Says {
        says(&self.verdict, head)
    }
}

/// What a verdict cell says about `head`.
fn says(verdict: &str, head: &str) -> Says {
    let low = verdict.to_ascii_lowercase();
    let first: String = low.chars().take_while(char::is_ascii_alphabetic).collect();
    if first == "yes" {
        // `YES for a, b; NO for <head>` approves the others, not the head.
        let not_this = head.get(..7).is_some_and(|h| {
            low.contains(&format!("no for {h}")) || low.contains(&format!("not for {h}"))
        });
        return if not_this { Says::No } else { Says::Yes };
    }
    let refused = matches!(first.as_str(), "no" | "not" | "nein")
        || ["withdraw", "correct", "retract", "content yes"]
            .iter()
            .any(|w| low.starts_with(w))
        || low.contains("not yet")
        || low.contains("withdraw");
    if refused {
        Says::No
    } else {
        Says::Nothing
    }
}

/// True when `commit` is one of the heads a sha cell starts with (also short, also the further entries of a cell that lists
/// several repos). Commits that only stand in the range text do not count.
fn names_head(cell: &str, commit: &str) -> bool {
    let outside_parens = cell.split(['(', ')']).step_by(2);
    outside_parens
        .flat_map(|p| p.split([';', '+']))
        .any(|part| {
            part.split_whitespace()
                .map(hex_start)
                .find(|h| h.len() >= 7)
                .is_some_and(|h| commit.starts_with(h))
        })
}

/// The rows of a file in the order they stand in it: a later row is further down.
#[must_use]
pub fn table(text: &str) -> Vec<Row> {
    text.lines().filter_map(Row::parse).collect()
}
