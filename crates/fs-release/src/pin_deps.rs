//! Pattern: Command (the registry-version pins of a repo: every dependency on a named crate gets the given minimum version, and a minimum is NEVER lowered).
//!
//! `fs-release pin-deps [DIR] --set NAME=VERSION ...` edits the `Cargo.toml` files of a checkout in place, line by line, so comments and layout stay
//! (a pin round is one commit per repo: the diff shows only the versions). The old minimum of a requirement is its lowest bound (`0.7.0`, `^0.14.4`, `>=0.11.0, <0.13.0`);
//! when it is already at or above the given version the line is left alone and reported as `kept`. `--check` writes nothing and ends rc 1 when a line would change.
//! The crate names are used as written (`fs-kernel-types`); a renamed crate (old name -> new name) is NOT done here, the owner of the repo does it.

use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

/// Arguments of `pin-deps`.
#[derive(Args, Debug, Clone)]
pub struct PinDepsArgs {
    /// The checkout whose `Cargo.toml` files are edited.
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// A crate and the minimum version it gets, `NAME=X.Y.Z` (repeatable).
    #[arg(long = "set", value_name = "NAME=VERSION", required = true)]
    pub set: Vec<String>,
    /// Write nothing; rc 1 when a line would change.
    #[arg(long)]
    pub check: bool,
}

/// What happened to one dependency line.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Changed { from: String, to: String },
    Kept { have: String, asked: String },
}

/// The numbers of a version text (`0.14`, `0.14.4`); missing parts count as 0.
fn triple(v: &str) -> Option<[u64; 3]> {
    let mut out = [0; 3];
    let mut parts = v.split('.');
    for slot in &mut out {
        match parts.next() {
            Some(p) => *slot = p.trim().parse().ok()?,
            None => break,
        }
    }
    parts.next().is_none().then_some(out)
}

/// The lowest bound a requirement names: the first comparator that is no upper bound.
fn old_minimum(req: &str) -> Option<[u64; 3]> {
    req.split(',')
        .map(str::trim)
        .filter(|c| !c.starts_with('<'))
        .find_map(|c| triple(c.trim_start_matches(['^', '~', '=', '>', ' '])))
}

/// What to do with a requirement text when `asked` is the new minimum.
fn decide(req: &str, asked: &str) -> Option<Outcome> {
    let want = triple(asked)?;
    let have = old_minimum(req)?;
    Some(if have >= want {
        Outcome::Kept {
            have: req.to_string(),
            asked: asked.to_string(),
        }
    } else {
        Outcome::Changed {
            from: req.to_string(),
            to: asked.to_string(),
        }
    })
}

/// The text between the quotes after `version = "` in `line`, with its byte range.
fn version_value(line: &str) -> Option<(usize, usize)> {
    let at = line.find("version")?;
    let after = &line[at + "version".len()..];
    let eq = after.trim_start().strip_prefix('=')?;
    let q = eq.trim_start().strip_prefix('"')?;
    let start = line.len() - q.len();
    Some((start, start + q.find('"')?))
}

/// The crate a dependency line names: `name = ...` (inline) or a `[...dependencies.name]` header.
fn key_of(line: &str) -> Option<&str> {
    let t = line.trim();
    if let Some(h) = t.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        return h
            .rsplit_once("dependencies.")
            .map(|(_, n)| n.trim_matches('"'));
    }
    let (k, _) = t.split_once('=')?;
    Some(k.trim().trim_matches('"'))
}

/// The value of `package = "X"` in `text` (an aliased dependency names its real crate there).
fn package_of(text: &str) -> Option<&str> {
    let at = text.find("package")?;
    let rest = text[at + "package".len()..]
        .trim_start()
        .strip_prefix('=')?;
    let q = rest.trim_start().strip_prefix('"')?;
    q.split('"').next()
}

/// The real crate of a `[...dependencies.KEY]` table: its `package = "X"` line, else the key. `rest` starts after the header line.
fn table_crate<'a>(key: &'a str, rest: &'a str) -> &'a str {
    rest.lines()
        .take_while(|l| !l.trim_start().starts_with('['))
        .find(|l| l.trim_start().starts_with("package"))
        .and_then(package_of)
        .unwrap_or(key)
}

/// Edits one manifest text; returns the new text and what happened per crate.
#[must_use]
pub fn edit(text: &str, set: &[(String, String)]) -> (String, Vec<(String, Outcome)>) {
    let mut out = String::with_capacity(text.len());
    let mut done = Vec::new();
    let mut table: Option<&str> = None; // the crate of a `[dependencies.NAME]` table we are inside
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        offset += line.len();
        let t = line.trim_start();
        let mut crate_name: Option<&str> = None;
        let named = |n: &str| set.iter().find(|(m, _)| m == n).map(|(m, _)| m.as_str());
        if t.starts_with('[') {
            table = key_of(line).and_then(|k| named(table_crate(k, &text[offset..])));
        } else if let Some(n) = table.filter(|_| t.starts_with("version")) {
            crate_name = Some(n);
        } else if table.is_none() && !t.starts_with('#') {
            crate_name = key_of(line).and_then(|k| named(package_of(line).unwrap_or(k)));
        }
        let asked = crate_name.and_then(|n| set.iter().find(|(m, _)| m == n));
        let value = asked.and_then(|_| {
            if table.is_some() {
                version_value(line)
            } else if let Some((_, rhs)) = line.split_once('=') {
                let base = line.len() - rhs.len();
                if rhs.trim_start().starts_with('"') {
                    let q = rhs.trim_start().strip_prefix('"')?;
                    let start = line.len() - q.len();
                    Some((start, start + q.find('"')?))
                } else {
                    version_value(rhs).map(|(a, b)| (a + base, b + base))
                }
            } else {
                None
            }
        });
        match (asked, value) {
            (Some((name, new)), Some((a, b))) => match decide(&line[a..b], new) {
                Some(Outcome::Changed { from, to }) => {
                    out.push_str(&line[..a]);
                    out.push_str(&to);
                    out.push_str(&line[b..]);
                    done.push((name.clone(), Outcome::Changed { from, to }));
                }
                Some(kept) => {
                    out.push_str(line);
                    done.push((name.clone(), kept));
                }
                None => out.push_str(line),
            },
            _ => out.push_str(line),
        }
    }
    (out, done)
}

/// Every `Cargo.toml` below `dir`, without `target`, `.git` and hidden worktree folders.
fn manifests(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if name != "target" && !name.starts_with('.') {
                manifests(&p, out);
            }
        } else if name == "Cargo.toml" {
            out.push(p);
        }
    }
}

/// `NAME=VERSION` pairs; a bad pair is an error text.
fn pairs(set: &[String]) -> Result<Vec<(String, String)>, String> {
    set.iter()
        .map(|s| match s.split_once('=') {
            Some((n, v)) if !n.is_empty() && triple(v).is_some() => {
                Ok((n.to_string(), v.to_string()))
            }
            _ => Err(format!(
                "pin-deps: `{s}` is not NAME=VERSION (a version like 0.8.6)"
            )),
        })
        .collect()
}

/// Runs the command; rc 0 = done (or nothing to do), 1 = `--check` found a line to change, 2 = bad input.
#[must_use]
pub fn run(a: &PinDepsArgs) -> i32 {
    let set = match pairs(&a.set) {
        Ok(s) => s,
        Err(m) => {
            eprintln!("{m}");
            return 2;
        }
    };
    let mut files = Vec::new();
    manifests(&a.dir, &mut files);
    files.sort();
    let mut changed = 0;
    let mut seen: Vec<String> = Vec::new();
    for f in files {
        let Ok(text) = fs::read_to_string(&f) else {
            continue;
        };
        let (new, done) = edit(&text, &set);
        for (name, o) in &done {
            seen.push(name.clone());
            match o {
                Outcome::Changed { from, to } => {
                    changed += 1;
                    println!("{}: {name} {from} -> {to}", f.display());
                }
                Outcome::Kept { have, asked } => {
                    println!("{}: {name} kept {have} (not below {asked})", f.display());
                }
            }
        }
        if new != text && !a.check && fs::write(&f, new).is_err() {
            eprintln!("pin-deps: cannot write {}", f.display());
            return 2;
        }
    }
    let missing: Vec<&str> = set
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| !seen.iter().any(|s| s == n))
        .collect();
    for name in &missing {
        println!("pin-deps: no dependency line names {name} (key or package) in any Cargo.toml: nothing was pinned for it");
    }
    i32::from(a.check && (changed > 0 || !missing.is_empty()))
}
