//! Pattern: Command (reads the live locks of every repo of the list with git, prints one line per lock and the total).

use std::fs;
use std::path::PathBuf;

use clap::Args;

use crate::retired_count::listing::org_listing;
use crate::retired_count::run::{git, origin_is, parse_list, Entry};

/// Arguments of `fs-ci old-url-count`.
#[derive(Args, Debug)]
pub struct OldUrlCountArgs {
    /// Where the checkouts are: one line `Owner/name<TAB>checkout folder` per repo (the file of `retired-count`); checked against the org listing.
    #[arg(long)]
    pub(super) repos: PathBuf,
    /// The old index URL as written in `.cargo/config.toml` (no `registry+` or `sparse+` prefix).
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

/// One repo: fetch (a failed fetch is an error), the main sha, every tracked `Cargo.lock` of `origin/main`: `(sha, [(path, count)])`.
fn read_repo(
    entry: &Entry,
    old: &str,
    root: Option<&std::path::Path>,
) -> Result<(String, Vec<(String, usize)>), String> {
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
    let listing = git(&entry.checkout, &["ls-tree", "-r", "--name-only", &sha])?;
    let mut locks = Vec::new();
    for path in listing
        .lines()
        .filter(|p| p.rsplit('/').next().is_some_and(|n| n == "Cargo.lock"))
    {
        let text = git(&entry.checkout, &["show", &format!("{sha}:{path}")])?;
        locks.push((
            path.to_string(),
            fs_tool_sys::registry_switch::count_old_lines(old, &text),
        ));
    }
    Ok((sha, locks))
}

/// Runs the command; rc 0 = total 0, every repo read, at least one lock seen; 1 = old lines left; 2 = bad input, an unlisted or unknown repo, an unreadable repo, or no lock at all.
#[must_use]
pub fn run(args: &OldUrlCountArgs) -> i32 {
    if let Err(m) = fs_tool_sys::registry_switch::Switch::new(&args.old, "https://count.invalid") {
        eprintln!("old-url-count: --old: {m}");
        return 2;
    }
    let entries = match fs::read_to_string(&args.repos)
        .map_err(|e| e.to_string())
        .and_then(|t| parse_list(&t))
    {
        Ok(entries) => entries,
        Err(m) => {
            eprintln!("old-url-count: {}: {m}", args.repos.display());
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
    let (mut total, mut locks_seen, mut unreadable, mut repos_with_old) =
        (0_usize, 0_usize, 0_usize, 0_usize);
    for (slug, archived) in &listing {
        let name = slug.rsplit('/').next().unwrap_or(slug);
        if !name.starts_with("fs-") {
            println!("{slug}: not an fs-* repo, not looked at");
        } else if *archived {
            println!("{slug}: archived (by the org listing), left out");
        } else if !entries.iter().any(|e| e.slug == *slug) {
            unreadable += 1;
            println!("unreadable\t{slug}: UNLISTED: a live fs-* repo of the org has no line in the repo file");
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
        if *archived {
            continue;
        }
        match read_repo(entry, &args.old, args.origin_root()) {
            Ok((sha, locks)) => {
                let mut repo_total = 0;
                for (path, n) in &locks {
                    println!("{}\t{path}\t{n}", entry.slug);
                    repo_total += n;
                }
                locks_seen += locks.len();
                total += repo_total;
                repos_with_old += usize::from(repo_total > 0);
                println!(
                    "repo\t{}\torigin/main {sha}\tlocks {}\told {repo_total}",
                    entry.slug,
                    locks.len()
                );
            }
            Err(m) => {
                unreadable += 1;
                println!("unreadable\t{}: {m}", entry.slug);
            }
        }
    }
    println!("total\t{total}\trepos with old lines {repos_with_old}\tlocks {locks_seen}\tunreadable {unreadable}");
    if unreadable > 0 || locks_seen == 0 {
        return 2;
    }
    i32::from(total > 0)
}
