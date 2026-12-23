//! Pattern: Command (reads the live state of every repo of the list with git, prints the count).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args;

use super::scan::{scan_repo, HitKind};

const RETIRED: &str = include_str!("../../../../data/retired-crate-names.tsv");

/// Arguments of `fs-ci retired-count`.
#[derive(Args, Debug)]
pub struct RetiredCountArgs {
    /// Where the checkouts are: one line `Owner/name<TAB>checkout folder` per repo; `#` starts a comment. The file is CHECKED against the org
    /// listing (every non-archived `fs-*` repo must have a line, every line must be a repo of the listing, the origin URL of the checkout must be
    /// the repo); the archived flag comes from the listing, never from the file.
    #[arg(long)]
    repos: PathBuf,
    /// The `gh` that lists the org (default: `gh` on the path).
    #[arg(long, default_value = "gh")]
    gh: PathBuf,
    /// Tests only (`cfg(test)`, never compiled into a shipped binary): the folder whose `<Owner>/<name>` subfolders are the origins.
    #[cfg(test)]
    #[arg(long, hide = true)]
    origin_root: Option<PathBuf>,
}

impl RetiredCountArgs {
    /// The arguments for a test (`cfg(test)` only).
    #[cfg(test)]
    #[doc(hidden)]
    #[must_use]
    pub fn for_test(repos: PathBuf, gh: PathBuf, origin_root: PathBuf) -> Self {
        Self {
            repos,
            gh,
            origin_root: Some(origin_root),
        }
    }

    /// The test folder of the origins; the shipped binary has none (the host is always github.com).
    fn origin_root(&self) -> Option<&Path> {
        #[cfg(test)]
        {
            self.origin_root.as_deref()
        }
        #[cfg(not(test))]
        {
            let _ = self;
            None
        }
    }
}

struct Entry {
    slug: String,
    checkout: PathBuf,
}

fn parse_list(text: &str) -> Result<Vec<Entry>, String> {
    let mut out: Vec<Entry> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        let [slug, dir] = cols.as_slice() else {
            return Err(format!("line {}: need `Owner/name<TAB>folder`", number + 1));
        };
        if out.iter().any(|e| e.slug == *slug) {
            return Err(format!("line {}: {slug} stands twice", number + 1));
        }
        out.push(Entry {
            slug: (*slug).into(),
            checkout: dir.into(),
        });
    }
    Ok(out)
}

/// The org listing: `(slug, archived)` of every repo (`gh api --paginate --slurp`; a failed call is an error, never an empty list).
fn org_listing(gh: &Path) -> Result<Vec<(String, bool)>, String> {
    let out = Command::new(gh)
        .args([
            "api",
            "--paginate",
            "--slurp",
            "orgs/FreeSynergy-Net/repos?per_page=100&type=all",
        ])
        .output()
        .map_err(|e| format!("gh: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "gh api failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let pages: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("the org listing is not JSON: {e}"))?;
    let mut repos = Vec::new();
    for page in pages.as_array().ok_or("the org listing has no pages")? {
        for repo in page
            .as_array()
            .ok_or("a page of the org listing is not a list")?
        {
            let slug = repo
                .get("full_name")
                .and_then(serde_json::Value::as_str)
                .ok_or("a listed repo has no full_name")?;
            let archived = repo
                .get("archived")
                .and_then(serde_json::Value::as_bool)
                .ok_or("a listed repo has no archived flag")?;
            repos.push((slug.to_string(), archived));
        }
    }
    if repos.is_empty() {
        return Err("the org listing is empty".into());
    }
    Ok(repos)
}

/// Is the origin URL of the checkout the repo of the line on GitHub (`https://github.com/Owner/name(.git)` or `git@github.com:Owner/name(.git)`)?
fn origin_is(checkout: &Path, slug: &str, root: Option<&Path>) -> Result<(), String> {
    let url = git(checkout, &["remote", "get-url", "origin"])?;
    let url = url.trim().trim_end_matches(".git");
    let allowed = match root {
        Some(root) => vec![format!("{}/{slug}", root.display())],
        None => vec![
            format!("https://github.com/{slug}"),
            format!("git@github.com:{slug}"),
            format!("ssh://git@github.com/{slug}"),
        ],
    };
    if allowed.iter().any(|a| a == url) {
        Ok(())
    } else {
        Err(format!(
            "the origin {url:?} is not {slug} on the expected host"
        ))
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    // a listed checkout is somebody else's folder: its own hooks and file-system monitor never run during our fetch and reads
    let out = Command::new("git")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "credential.helper=",
        ])
        .env("GIT_TERMINAL_PROMPT", "0")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// One repo: fetch (a failed fetch is an error), the main sha, the tracked manifests and locks read from `origin/main`.
fn read_repo(
    entry: &Entry,
    old: &BTreeSet<String>,
    root: Option<&Path>,
) -> Result<(String, Vec<super::scan::Hit>), String> {
    origin_is(&entry.checkout, &entry.slug, root)?;
    // the refspec is explicit: a single-branch clone or a narrowed `remote.origin.fetch` must not leave an old `origin/main` behind a line that says "fetched"
    git(
        &entry.checkout,
        &[
            "fetch",
            "--quiet",
            "origin",
            "+refs/heads/main:refs/remotes/origin/main",
        ],
    )?;
    let sha = git(&entry.checkout, &["rev-parse", "refs/remotes/origin/main"])?
        .trim()
        .to_string();
    let listing = git(&entry.checkout, &["ls-tree", "-r", "--name-only", &sha])?;
    let mut files = Vec::new();
    for path in listing.lines().filter(|p| {
        p.rsplit('/')
            .next()
            .is_some_and(|n| n == "Cargo.toml" || n == "Cargo.lock")
    }) {
        files.push((
            path.to_string(),
            git(&entry.checkout, &["show", &format!("{sha}:{path}")])?,
        ));
    }
    Ok((sha, scan_repo(&files, old)?))
}

/// Runs the command; rc 0 = both counts are 0 and every repo was read, 1 = a use, a pointer folder or an unreadable repo remains, 2 = bad input.
#[must_use]
pub fn run(args: &RetiredCountArgs) -> i32 {
    let old: BTreeSet<String> = match fs_tool_pointer_text::RetiredNames::parse(RETIRED) {
        Ok(names) => names.into_rows().into_keys().collect(),
        Err(message) => {
            eprintln!("retired-count: {message}");
            return 2;
        }
    };
    let entries = match fs::read_to_string(&args.repos)
        .map_err(|e| e.to_string())
        .and_then(|t| parse_list(&t))
    {
        Ok(entries) => entries,
        Err(message) => {
            eprintln!("retired-count: {}: {message}", args.repos.display());
            return 2;
        }
    };
    let listing = match org_listing(&args.gh) {
        Ok(listing) => listing,
        Err(message) => {
            eprintln!("retired-count: {message}");
            return 2;
        }
    };
    let (mut consumers, mut folders, mut unreadable) = (0_usize, 0_usize, 0_usize);
    // the file is checked against the listing: a repo of the org that has no line, and a line of a repo that is not in the org, are both red
    for (slug, archived) in &listing {
        let name = slug.rsplit('/').next().unwrap_or(slug);
        if !name.starts_with("fs-") {
            println!("{slug}: not an fs-* repo, not looked at");
        } else if *archived {
            println!("{slug}: archived (by the org listing), left out");
        } else if !entries.iter().any(|e| e.slug == *slug) {
            unreadable += 1;
            println!("{slug}: UNLISTED: a live fs-* repo of the org has no line in the repo file");
        }
    }
    for entry in &entries {
        let Some((_, archived)) = listing.iter().find(|(slug, _)| *slug == entry.slug) else {
            unreadable += 1;
            println!("{}: UNKNOWN: not a repo of the org listing", entry.slug);
            continue;
        };
        if *archived {
            continue;
        }
        match read_repo(entry, &old, args.origin_root()) {
            Ok((sha, hits)) => {
                println!("{}: origin/main {sha}, fetched {}", entry.slug, now());
                for hit in &hits {
                    match hit.kind {
                        HitKind::Consumer => consumers += 1,
                        HitKind::PointerFolder => folders += 1,
                    }
                    println!("  {:?} {} in {}", hit.kind, hit.name, hit.file);
                }
            }
            Err(message) => {
                unreadable += 1;
                println!("{}: UNREADABLE: {message}", entry.slug);
            }
        }
    }
    println!("retired-count: consumers {consumers}, pointer folders still there {folders}, unreadable repos {unreadable}");
    i32::from(consumers + folders + unreadable > 0)
}

fn now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("at unix time {seconds}")
}
