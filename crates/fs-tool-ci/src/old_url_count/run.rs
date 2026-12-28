//! Pattern: Command (reads the live locks and cargo configs of every repo of the list with git, prints one line per file and the total).

use std::fs;
use std::path::PathBuf;

use clap::Args;

use crate::retired_count::listing::org_listing;
use crate::retired_count::run::{git, origin_is, parse_list, Entry};

/// Arguments of `fs-ci old-url-count`.
#[derive(Args, Debug)]
pub struct OldUrlCountArgs {
    /// Where the checkouts are: one line `Owner/name<TAB>checkout folder` per repo (the file of `retired-count`). EVERY non-archived repo of the org needs a
    /// line here or a line in `--skip`; a line of a repo that is not in the org listing is red.
    #[arg(long)]
    pub(super) repos: PathBuf,
    /// The repos that are deliberately NOT counted, as DATA: one line `Owner/name<TAB>reason` per repo (`#` starts a comment). A repo without a reason, a repo
    /// that is also in `--repos`, and a line of a repo that is not in the org listing are red. A foreign mirror is skipped here with its reason, never by a name rule.
    #[arg(long)]
    pub(super) skip: PathBuf,
    /// The old index URL as written in `.cargo/config.toml` (https, no `registry+` or `sparse+` prefix).
    #[arg(long, value_name = "URL")]
    pub(super) old: String,
    /// The `gh` that lists the org (default: `gh` on the path).
    #[arg(long, default_value = "gh")]
    pub(super) gh: PathBuf,
    /// Tests only (`cfg(test)`): the folder whose `<Owner>/<name>` subfolders are the origins.
    #[cfg(test)]
    #[arg(long, hide = true)]
    pub(super) origin_root: Option<PathBuf>,
}

impl OldUrlCountArgs {
    fn origin_root(&self) -> Option<&std::path::Path> {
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

/// `(slug, reason)` per skipped repo; a missing reason or a repeated repo is an error.
fn parse_skip(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if line.is_empty() {
            continue;
        }
        let Some((slug, reason)) = line.split_once('\t') else {
            return Err(format!("line {}: need `Owner/name<TAB>reason`", number + 1));
        };
        if reason.trim().is_empty() {
            return Err(format!("line {}: {slug} has no reason", number + 1));
        }
        if out.iter().any(|(s, _)| s == slug.trim()) {
            return Err(format!("line {}: {slug} stands twice", number + 1));
        }
        out.push((slug.trim().to_string(), reason.trim().to_string()));
    }
    Ok(out)
}

/// What one repo says on `origin/main`: the sha and `(path, old lines)` of every tracked `Cargo.lock` and `.cargo/config(.toml)`.
struct Counted {
    sha: String,
    files: Vec<(String, usize)>,
}

/// One repo: fetch (a failed fetch is an error), the main sha, every tracked lock and cargo config of `origin/main`. A symlinked lock or config
/// (git mode 120000) cannot be read through git and is an error, never a 0.
fn read_repo(entry: &Entry, old: &str, root: Option<&std::path::Path>) -> Result<Counted, String> {
    origin_is(&entry.checkout, &entry.slug, root)?;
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
    // `<mode> <type> <object>\t<path>` per tracked file
    // `-z`: NUL-separated, so a path with unusual bytes is not quoted by git and still matches `Cargo.lock`
    let listing = git(&entry.checkout, &["ls-tree", "-r", "-z", &sha])?;
    let mut files = Vec::new();
    for row in listing.split('\0').filter(|r| !r.is_empty()) {
        let Some((meta, path)) = row.split_once('\t') else {
            continue;
        };
        let name = path.rsplit('/').next().unwrap_or(path);
        let in_cargo_dir = path.rsplit('/').nth(1) == Some(".cargo");
        let is_lock = name == "Cargo.lock";
        let is_config = in_cargo_dir && (name == "config.toml" || name == "config");
        if !is_lock && !is_config {
            continue;
        }
        if meta.starts_with("120000") {
            return Err(format!(
                "{path} is a symlink in git: it cannot be counted through git"
            ));
        }
        let text = git(&entry.checkout, &["show", &format!("{sha}:{path}")])?;
        let n = if is_lock {
            fs_tool_sys::registry_switch::count_old_lines(old, &text)
        } else {
            fs_tool_sys::registry_switch::count_old_config_lines(old, &text)
        };
        files.push((path.to_string(), n));
    }
    Ok(Counted { sha, files })
}

/// Runs the command; rc 0 = total 0, every repo read, at least one lock or config seen; 1 = old lines left; 2 = bad input, an unlisted, unknown or unreadable
/// repo, a skip line without reason, or no file seen at all. NOT counted: old tags and branches other than `main` (after the old index is deleted an old tag
/// cannot be rebuilt), repos in `--skip`, archived repos.
#[must_use]
pub fn run(args: &OldUrlCountArgs) -> i32 {
    let old = match fs_tool_sys::registry_switch::check_old(&args.old) {
        Ok(old) => old,
        Err(m) => {
            eprintln!("old-url-count: --old: {m}");
            return 2;
        }
    };
    let read =
        |path: &PathBuf| fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
    let entries = match read(&args.repos).and_then(|t| parse_list(&t)) {
        Ok(entries) => entries,
        Err(m) => {
            eprintln!("old-url-count: {m}");
            return 2;
        }
    };
    let skipped = match read(&args.skip).and_then(|t| parse_skip(&t)) {
        Ok(skipped) => skipped,
        Err(m) => {
            eprintln!("old-url-count: {m}");
            return 2;
        }
    };
    let listing = match org_listing(&args.gh) {
        Ok(listing) => listing,
        Err(m) => {
            eprintln!("old-url-count: {m}");
            return 2;
        }
    };
    let (mut total, mut files_seen, mut unreadable, mut repos_with_old) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    for (slug, archived) in &listing {
        let skip = skipped.iter().find(|(s, _)| s == slug);
        let listed = entries.iter().any(|e| e.slug == *slug);
        if *archived {
            println!("{slug}: archived (by the org listing), left out");
        } else if let Some((_, reason)) = skip {
            if listed {
                unreadable += 1;
                println!("unreadable\t{slug}: in --repos AND in --skip");
            } else {
                println!("{slug}: skipped on purpose: {reason}");
            }
        } else if !listed {
            unreadable += 1;
            println!("unreadable\t{slug}: UNLISTED: a live repo of the org has no line in --repos or --skip");
        }
    }
    for (slug, _) in &skipped {
        if !listing.iter().any(|(s, _)| s == slug) {
            unreadable += 1;
            println!("unreadable\t{slug}: UNKNOWN: a --skip line of a repo that is not in the org listing");
        }
    }
    for entry in &entries {
        let Some((_, archived)) = listing.iter().find(|(slug, _)| *slug == entry.slug) else {
            unreadable += 1;
            println!(
                "unreadable\t{}: UNKNOWN: not a repo of the org listing",
                entry.slug
            );
            continue;
        };
        if *archived || skipped.iter().any(|(s, _)| *s == entry.slug) {
            continue;
        }
        match read_repo(entry, &old, args.origin_root()) {
            Ok(counted) => {
                let repo_total: usize = counted.files.iter().map(|(_, n)| n).sum();
                for (path, n) in &counted.files {
                    println!("{}\t{path}\t{n}", entry.slug);
                }
                files_seen += counted.files.len();
                total += repo_total;
                repos_with_old += usize::from(repo_total > 0);
                println!(
                    "repo\t{}\torigin/main {}\tfiles {}\told {repo_total}",
                    entry.slug,
                    counted.sha,
                    counted.files.len()
                );
            }
            Err(m) => {
                unreadable += 1;
                println!("unreadable\t{}: {m}", entry.slug);
            }
        }
    }
    println!("total\t{total}\trepos with old lines {repos_with_old}\tfiles {files_seen}\tunreadable {unreadable}");
    println!("not counted: old tags and branches other than main (after the old index is deleted an old tag cannot be rebuilt)");
    if unreadable > 0 || files_seen == 0 {
        return 2;
    }
    i32::from(total > 0)
}
