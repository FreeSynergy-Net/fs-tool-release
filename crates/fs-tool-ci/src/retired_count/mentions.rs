//! Pattern: Specification (the third count of `retired-count`: every other tracked text file that still holds an old crate name as a whole word).
//!
//! The candidates come from `git grep -I` on the tree of `origin/main` (binary files skipped, `Cargo.lock` left to the consumer count); this module keeps only
//! the lines where the old name stands as a whole token, so `fs-types` does not hit `fs-types-records` and `fs-kernel-types` does not hit `fs-types`. The
//! identifier spelling (`fs_types`) counts too. Only names that start with `fs-` are looked for: a retired name like `regenerate` is an English word and
//! cannot be told from prose. Files that must keep old names (release history, the rename data itself) are listed as DATA in
//! `data/retired-mentions-allowed.tsv` (`repo<TAB>path<TAB>reason`; repo `*` = any repo; path `**/<file name>` = that file name at any depth).

use std::collections::BTreeSet;

/// One line that still names an old crate.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mention {
    /// The tracked file.
    pub file: String,
    /// The line number, counted from 1.
    pub line: usize,
    /// The old crate name.
    pub name: String,
}

impl Mention {
    /// Is the file prose (`.md`, `.markdown`, `.rst`, `.adoc`)? A `.txt` is NOT prose here: a data list read by a tool of another repo is a `.txt` too. Everything else (workflows, scripts, toml, data, sources) is executable or config and counts as code.
    #[must_use]
    pub fn is_doc(&self) -> bool {
        let extension = self
            .file
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        self.file.contains('.') && matches!(extension.as_str(), "md" | "markdown" | "rst" | "adoc")
    }
}

/// The names of the list that are looked for in text: those that start with `fs-`.
#[must_use]
pub fn looked_for(old: &BTreeSet<String>) -> BTreeSet<String> {
    old.iter()
        .filter(|n| n.starts_with("fs-"))
        .cloned()
        .collect()
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// The old names that stand as a whole token in one line (a token is a run of letters, digits, `-` and `_`; `fs_x` is read as `fs-x`).
#[must_use]
pub fn names_in_line(line: &str, names: &BTreeSet<String>) -> Vec<String> {
    let mut out = BTreeSet::new();
    for token in line
        .split(|c: char| !is_token_char(c))
        .filter(|t| !t.is_empty())
    {
        let spelled = token.replace('_', "-");
        if names.contains(&spelled) {
            out.insert(spelled);
        }
    }
    out.into_iter().collect()
}

/// The allowed paths: `(repo, path)` lines of the data file.
#[derive(Debug, Default)]
pub struct Allowed(Vec<(String, String)>);

impl Allowed {
    /// Reads the data file (`repo<TAB>path<TAB>reason`, `#` comments, a line without a reason is an error).
    ///
    /// # Errors
    /// A line that is not three columns with a non-empty reason.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rows = Vec::new();
        for (number, line) in text.lines().enumerate() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = line.splitn(3, '\t').collect();
            match cols.as_slice() {
                [repo, path, reason] if !reason.trim().is_empty() => {
                    rows.push(((*repo).to_string(), (*path).to_string()));
                }
                _ => {
                    return Err(format!(
                        "allowed line {}: need `repo<TAB>path<TAB>reason`",
                        number + 1
                    ))
                }
            }
        }
        Ok(Self(rows))
    }

    /// Is this file of this repo allowed to keep old names?
    #[must_use]
    pub fn allows(&self, repo: &str, path: &str) -> bool {
        self.0.iter().any(|(r, p)| {
            (r == "*" || r == repo)
                && match p.strip_prefix("**/") {
                    Some(name) => path.rsplit('/').next() == Some(name),
                    None => p == path,
                }
        })
    }
}

/// The records of `git grep -z -I -n <sha>` output: `<sha>:<path> NUL <line number> NUL <text> NL` (a path may hold `:` or a line break, since NUL ends it).
///
/// # Errors
/// A record of another shape: never skipped silently.
pub fn parse_grep_z(sha: &str, out: &[u8]) -> Result<Vec<(String, usize, String)>, String> {
    let bad = || {
        format!(
            "unexpected git grep output near {:?}",
            String::from_utf8_lossy(&out[..out.len().min(80)])
        )
    };
    let mut records = Vec::new();
    let mut rest = out;
    while !rest.is_empty() {
        let end = |bytes: &[u8], mark: u8| bytes.iter().position(|b| *b == mark);
        let path_end = end(rest, 0).ok_or_else(bad)?;
        let number_end = end(&rest[path_end + 1..], 0).ok_or_else(bad)? + path_end + 1;
        let text_end =
            end(&rest[number_end + 1..], b'\n').map_or(rest.len(), |n| n + number_end + 1);
        let path = String::from_utf8_lossy(&rest[..path_end]).into_owned();
        let path = path
            .strip_prefix(&format!("{sha}:"))
            .ok_or_else(bad)?
            .to_string();
        let number = String::from_utf8_lossy(&rest[path_end + 1..number_end])
            .parse()
            .map_err(|_| bad())?;
        records.push((
            path,
            number,
            String::from_utf8_lossy(&rest[number_end + 1..text_end]).into_owned(),
        ));
        rest = rest.get(text_end + 1..).unwrap_or_default();
    }
    Ok(records)
}

/// The mentions in the tracked text files of one tree (`git grep -I -n -F` for the candidates, then the whole-token test; `Cargo.lock` and the allowed files are left out).
/// Returns the mentions that count and how many lines were allowed.
///
/// # Errors
/// `git grep` failed (exit code above 1) or printed a line of another shape: the repo is unreadable, never clean.
pub fn read_mentions(
    checkout: &std::path::Path,
    repo: &str,
    sha: &str,
    names: &BTreeSet<String>,
    allowed: &Allowed,
) -> Result<(Vec<Mention>, usize), String> {
    if names.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let mut command = std::process::Command::new("git");
    // a listed checkout is somebody else's folder: its own hooks and file-system monitor never run
    command
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
        ])
        .arg("-C")
        .arg(checkout)
        .args(["grep", "-z", "-I", "-n", "--no-color", "-E"]);
    for name in names {
        // every `-` of the name may be spelled `_` in an identifier, also mixed (`fs_a-b`): the candidates by regex, the whole-token test follows
        command.arg("-e").arg(name.replace('-', "[-_]"));
    }
    let out = command
        .arg(sha)
        .args(["--", ".", ":(exclude,glob)**/Cargo.lock"])
        .output()
        .map_err(|e| format!("git grep: {e}"))?;
    // exit code 1 = no line matched, which is a clean answer; anything else above 1 is a failure
    if out.status.code() != Some(0) && out.status.code() != Some(1) {
        return Err(format!(
            "git grep: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let (mut found, mut skipped) = (BTreeSet::new(), 0_usize);
    for (path, line, text) in parse_grep_z(sha, &out.stdout)? {
        for name in names_in_line(&text, names) {
            if allowed.allows(repo, &path) {
                skipped += 1;
            } else {
                found.insert(Mention {
                    file: path.clone(),
                    line,
                    name,
                });
            }
        }
    }
    Ok((found.into_iter().collect(), skipped))
}
