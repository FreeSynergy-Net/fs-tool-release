//! Pattern: Command (reads the live state of every repo of the list with git, prints the count).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::args::RetiredCountArgs;
use super::listing::org_listing;
use super::mentions::{looked_for, read_mentions, Allowed, Mention};
use super::scan::{scan_repo, HitKind};
use super::tally::{DocList, Tally};

const RETIRED: &str = include_str!("../../../../data/retired-crate-names.tsv");
const RETIRED_WAVE: &str = include_str!("../../../../data/retired-names-wave.toml");
const ALLOWED: &str = include_str!("../../../../data/retired-mentions-allowed.tsv");

pub(crate) struct Entry {
    pub(crate) slug: String,
    pub(crate) checkout: PathBuf,
}

pub(crate) fn parse_list(text: &str) -> Result<Vec<Entry>, String> {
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

/// Is the origin URL of the checkout the repo of the line on GitHub (`https://github.com/Owner/name(.git)` or `git@github.com:Owner/name(.git)`)?
pub(crate) fn origin_is(checkout: &Path, slug: &str, root: Option<&Path>) -> Result<(), String> {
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

pub(crate) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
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

/// What one repo says: the sha of `origin/main`, the uses in manifests and locks, the mentions in other text and how many mention lines were allowed.
struct Read {
    sha: String,
    hits: Vec<super::scan::Hit>,
    mentions: Vec<Mention>,
    allowed: usize,
}

/// One repo: fetch (a failed fetch is an error), the main sha, the tracked manifests and locks read from `origin/main`, then the text files.
fn read_repo(
    entry: &Entry,
    old: &BTreeSet<String>,
    allowed: &Allowed,
    root: Option<&Path>,
) -> Result<Read, String> {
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
    let hits = scan_repo(&files, old)?;
    let repo = entry.slug.rsplit('/').next().unwrap_or(&entry.slug);
    let (mentions, allowed) =
        read_mentions(&entry.checkout, repo, &sha, &looked_for(old), allowed)?;
    Ok(Read {
        sha,
        hits,
        mentions,
        allowed,
    })
}

/// The old names to count (all of the list, or those of `--name`; an unknown `--name` is an error, so a typo never gives a false green) and the allowed files.
fn names_and_allowed(args: &RetiredCountArgs) -> Result<(BTreeSet<String>, Allowed), String> {
    let mut old: BTreeSet<String> =
        fs_tool_pointer_text::RetiredNames::parse_with_wave(RETIRED, RETIRED_WAVE)?
            .into_rows()
            .into_keys()
            .collect();
    if let Some(unknown) = args.only.iter().find(|n| !old.contains(*n)) {
        return Err(format!(
            "--name {unknown}: not an old name of data/retired-crate-names.tsv or data/retired-names-wave.toml"
        ));
    }
    if !args.only.is_empty() {
        old.retain(|n| args.only.contains(n));
    }
    // a green gate never skips these silently: their consumer count still counts, only the text search is left out
    let not_in_text: Vec<&str> = old
        .iter()
        .filter(|n| !n.starts_with("fs-"))
        .map(String::as_str)
        .collect();
    println!(
        "not looked for in text (not fs-*): {}",
        not_in_text.join(" ")
    );
    Ok((old, Allowed::parse(ALLOWED)?))
}

/// Runs the command; rc 0 = no use, pointer folder or code/config mention remains and every repo was read (docs do not block; `wave-closed: true` only at 0 everywhere), 1 = otherwise, 2 = bad input.
#[must_use]
pub fn run(args: &RetiredCountArgs) -> i32 {
    let (old, allowed) = match names_and_allowed(args) {
        Ok(both) => both,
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
    let (mut consumers, mut folders, mut code_lines, mut doc_lines, mut unreadable) =
        (0_usize, 0_usize, 0_usize, 0_usize, 0_usize);
    let mut doc_list = DocList::default();
    let mut tally = Tally::default();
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
        match read_repo(entry, &old, &allowed, args.origin_root()) {
            Ok(read) => {
                let docs = read.mentions.iter().filter(|m| m.is_doc()).count();
                println!(
                    "{}: origin/main {}, fetched {}, mentions={} (code/config {}, docs {docs}, allowed lines {})",
                    entry.slug,
                    read.sha,
                    now(),
                    read.mentions.len(),
                    read.mentions.len() - docs,
                    read.allowed
                );
                doc_lines += docs;
                code_lines += read.mentions.len() - docs;
                doc_list.add(&entry.slug, &read.mentions);
                tally.add(&read.hits, &read.mentions);
                // the first five, code and config first: they are the ones that block
                let mut shown: Vec<&Mention> = read.mentions.iter().collect();
                shown.sort_by_key(|m| m.is_doc());
                for m in shown.into_iter().take(5) {
                    println!("  mention {} at {}:{}", m.name, m.file, m.line);
                }
                for hit in &read.hits {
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
    tally.print();
    if let Some(path) = &args.doc_list {
        if let Err(e) = fs::write(path, doc_list.render()) {
            eprintln!("retired-count: {}: {e}", path.display());
            return 2;
        }
    }
    // the deletion gate: uses, pointer folders and mentions in code or config; the wave is closed only when the all-strings count is 0 everywhere, docs included
    let closed = consumers + folders + code_lines + doc_lines + unreadable == 0;
    println!("retired-count: consumers {consumers}, pointer folders still there {folders}, mentions in code/config {code_lines}, in docs {doc_lines}, unreadable repos {unreadable}");
    println!("wave-closed: {closed}");
    i32::from(consumers + folders + code_lines + unreadable > 0)
}

fn now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("at unix time {seconds}")
}
