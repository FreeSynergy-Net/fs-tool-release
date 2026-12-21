//! Pattern: Template Method (one rule text from data, applied to every caller file of a checkout: read, compare, patch only the top-level
//! `concurrency:` block).
//!
//! `fs-release ci-cancel [--write] <checkout>...` makes the callers `check.yml`, `windows.yml` and `semver.yml` of a checkout carry the cancel rule
//! of `data/ci-cancel.toml` (template K1). Without `--write` it only reports (rc 1 = a caller differs); a caller file that is not there is
//! skipped (a repo has the callers it needs). Nothing but the top-level `concurrency:` block is touched.

use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;
use serde::Deserialize;

const RULE: &str = include_str!("../../../data/ci-cancel.toml");

#[derive(Deserialize)]
struct Rule {
    group_ref: String,
    cancel: String,
    comment: Vec<String>,
    caller: Vec<Caller>,
}

#[derive(Deserialize)]
struct Caller {
    file: String,
    prefix: String,
}

/// Arguments of `ci-cancel`.
#[derive(Args, Clone)]
pub struct CiCancelArgs {
    /// Checkouts whose callers are read.
    #[arg(required = true)]
    dirs: Vec<PathBuf>,
    /// Write the rule into the callers that differ (default: report only).
    #[arg(long)]
    write: bool,
}

fn block(rule: &Rule, caller: &Caller) -> String {
    let mut out = String::new();
    for line in &rule.comment {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&format!(
        "concurrency:\n  group: {}-${{{{ github.workflow }}}}-{}\n  cancel-in-progress: {}\n",
        caller.prefix,
        rule.group_ref,
        rule.cancel
    ));
    out
}

/// The text with the rule in it, or `None` when the text carries it already.
fn patched(text: &str, rule: &Rule, caller: &Caller) -> Option<String> {
    let want = block(rule, caller);
    let lines: Vec<&str> = text.lines().collect();
    let top = |l: &&str, key: &str| l.starts_with(key);
    let (from, to) = match lines.iter().position(|l| top(l, "concurrency:")) {
        Some(start) => {
            let mut from = start;
            while from > 0 && lines[from - 1].starts_with('#') {
                from -= 1;
            }
            let end = lines[start + 1..]
                .iter()
                .position(|l| !(l.starts_with(' ') || l.starts_with('\t')))
                .map_or(lines.len(), |n| start + 1 + n);
            (from, end)
        }
        None => {
            let jobs = lines.iter().position(|l| top(l, "jobs:"))?;
            (jobs, jobs)
        }
    };
    let mut out: Vec<String> = lines[..from].iter().map(|l| (*l).to_owned()).collect();
    out.extend(want.lines().map(str::to_owned));
    if to == from {
        out.push(String::new());
    }
    out.extend(lines[to..].iter().map(|l| (*l).to_owned()));
    let mut joined = out.join("\n");
    joined.push('\n');
    (joined != text).then_some(joined)
}

fn one(dir: &Path, rule: &Rule, write: bool) -> Result<usize, String> {
    let mut differ = 0;
    for caller in &rule.caller {
        let path = dir.join(&caller.file);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Some(new) = patched(&text, rule, caller) else {
            continue;
        };
        differ += 1;
        if write {
            fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("written: {}", path.display());
        } else {
            println!("differs: {}", path.display());
        }
    }
    Ok(differ)
}

/// Runs the command; rc 0 = all callers carry the rule (or were written), 1 = a caller differs, 2 = bad input.
pub fn run(args: &CiCancelArgs) -> i32 {
    let rule: Rule = match toml::from_str(RULE) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("ci-cancel: data/ci-cancel.toml: {e}");
            return 2;
        }
    };
    let mut differ = 0;
    for dir in &args.dirs {
        match one(dir, &rule, args.write) {
            Ok(n) => differ += n,
            Err(e) => {
                eprintln!("ci-cancel: {e}");
                return 2;
            }
        }
    }
    if differ > 0 && !args.write {
        eprintln!("ci-cancel: {differ} caller(s) differ (run with --write)");
        return 1;
    }
    println!("GREEN ci-cancel");
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> Rule {
        toml::from_str(RULE).expect("rule data")
    }

    #[test]
    fn inserts_before_jobs_and_is_stable() {
        let r = rule();
        let c = &r.caller[0];
        let text = "name: check\non:\n  push:\n\njobs:\n  check:\n    uses: x\n";
        let once = patched(text, &r, c).expect("changes");
        assert!(once.contains("concurrency:\n  group: fs-check-"));
        assert!(once.contains("github.sha || github.ref"));
        assert!(once.contains("jobs:\n  check:\n    uses: x\n"));
        assert!(patched(&once, &r, c).is_none());
    }

    #[test]
    fn replaces_an_old_block_with_its_comment() {
        let r = rule();
        let c = &r.caller[1];
        let text = "on:\n  push:\n# old\nconcurrency:\n  group: a-${{ github.ref }}\n  cancel-in-progress: true\n\njobs:\n  w:\n    uses: y\n";
        let new = patched(text, &r, c).expect("changes");
        assert!(!new.contains("# old"));
        assert!(!new.contains("cancel-in-progress: true"));
        assert!(new.contains("fs-windows-"));
        assert_eq!(new.matches("concurrency:").count(), 1);
        assert!(new.contains("jobs:\n  w:\n    uses: y\n"));
    }
}
