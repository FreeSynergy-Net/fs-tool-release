//! Pattern: Command (`pin-deps`: the arguments, the walk over the manifests and the report).

use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use super::edit::{edit, triple, Outcome};
use super::names;

/// Arguments of `pin-deps`.
#[derive(Args, Debug, Clone)]
pub struct PinDepsArgs {
    /// The checkout whose `Cargo.toml` files are edited.
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// A crate and the minimum version it gets, `NAME=X.Y.Z` (repeatable).
    #[arg(
        long = "set",
        value_name = "NAME=VERSION",
        required_unless_present_any = ["registry", "count_old"]
    )]
    pub set: Vec<String>,
    /// The registry switch (R5): the new repository URL; `--old-registry` names the old one. Rewrites `.cargo/config.toml` and the source lines of
    /// `Cargo.lock`, lists every other place that names the old address (rc 1 while one is left); versions and checksums never change.
    #[arg(long, value_name = "URL", requires = "old_registry")]
    pub registry: Option<String>,
    /// The old index URL of the switch, as written in `.cargo/config.toml`.
    #[arg(long, value_name = "URL", requires = "registry")]
    pub old_registry: Option<String>,
    /// The old-address count (R5, read only): the old index URL (https, with owner and repository in its path; anything else is rc 2); prints the count of lines that
    /// name the old index per `Cargo.lock` below `dir` and the total. rc 1 while the total is above 0, rc 2 when the URL is refused, `dir` is missing, a folder, lock or
    /// symlinked lock could not be read, or no `Cargo.lock` was seen at all (the total is then no proof). Counted: every line that holds the path of the old index in any
    /// spelling (`registry+`, `sparse+`, `git+`, `ssh://`, `git@host:`, with or without a trailing slash or `.git`, any case); the new address never matches. Nothing is written.
    #[arg(long, value_name = "URL", conflicts_with_all = ["registry", "old_registry", "set"])]
    pub count_old: Option<String>,
    /// Write nothing; rc 1 when a line would change.
    #[arg(long)]
    pub check: bool,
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

/// The old-address count (`--count-old`): one line per lock below `dir`, the unreadable places and the total.
fn count(dir: &Path, old: &str) -> i32 {
    // the same check the org count makes: an address without owner and repository would match nothing and prove a false 0
    let old = match fs_tool_sys::registry_switch::check_old(old) {
        Ok(old) => old,
        Err(m) => {
            eprintln!("pin-deps: --count-old: {m}");
            return 2;
        }
    };
    let counted = super::count_dir(dir, &old);
    let mut total = 0;
    for (path, n) in &counted.locks {
        println!("{}\t{n}", path.display());
        total += n;
    }
    for u in &counted.unreadable {
        println!("unreadable\t{u}");
    }
    println!("total\t{total}");
    // A count that could not look everywhere, or saw no lock at all, is no proof of 0.
    if !counted.unreadable.is_empty() || counted.locks.is_empty() {
        return 2;
    }
    i32::from(total > 0)
}

/// Runs the command; rc 0 = done (or nothing to do), 1 = `--check` found a line to change, 2 = bad input.
#[must_use]
pub fn run(a: &PinDepsArgs) -> i32 {
    if let Some(old) = &a.count_old {
        return count(&a.dir, old);
    }
    let switched = match (&a.registry, &a.old_registry) {
        (Some(new), Some(old)) => match super::Switch::new(old, new) {
            Ok(sw) => Some(super::switch_dir(&a.dir, &sw, a.check)),
            Err(m) => {
                eprintln!("pin-deps: {m}");
                return 2;
            }
        },
        _ => None,
    };
    let mut registry_rc = 0;
    if let Some(sw) = &switched {
        for f in &sw.changed {
            println!("{}: registry address switched", f.display());
        }
        for l in &sw.left {
            println!("pin-deps: still names the old address: {l}");
        }
        registry_rc = i32::from(!sw.left.is_empty() || (a.check && !sw.changed.is_empty()));
        if a.set.is_empty() {
            return registry_rc;
        }
    }
    let set = match pairs(&a.set) {
        Ok(s) => s,
        Err(m) => {
            eprintln!("{m}");
            return 2;
        }
    };
    let retired = names::retired_names();
    if let Some((old, new)) = set
        .iter()
        .find_map(|(n, _)| retired.get(n).map(|new| (n, new)))
    {
        eprintln!("pin-deps: `{old}` is a retired crate name (its pointer only re-exports `{new}`): ask for `--set {new}=VERSION`");
        return 2;
    }
    let mut files = Vec::new();
    manifests(&a.dir, &mut files);
    files.sort();
    let mut changed = 0;
    let mut seen: Vec<String> = Vec::new();
    let mut renamed: Vec<String> = Vec::new();
    let mut conflicts = 0;
    for f in files {
        let Ok(text) = fs::read_to_string(&f) else {
            continue;
        };
        let edited = edit(&text, &set, &retired);
        for (old, new) in &edited.conflicts {
            conflicts += 1;
            println!("{}: both {old} and {new} are dependencies of this manifest: remove the old line, nothing was renamed", f.display());
        }
        for (old, new) in &edited.renamed {
            changed += 1;
            println!("{}: {old} renamed to {new}", f.display());
            renamed.push(old.clone());
        }
        let (new, done) = (edited.text, edited.done);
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
    renamed.sort();
    renamed.dedup();
    for old in &renamed {
        names::report_uses(&a.dir, old);
    }
    let missing: Vec<&str> = set
        .iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| !seen.iter().any(|s| s == n))
        .collect();
    for name in &missing {
        println!("pin-deps: no dependency line names {name} (key or package) in any Cargo.toml: nothing was pinned for it");
    }
    registry_rc.max(i32::from(
        conflicts > 0 || (a.check && (changed > 0 || !missing.is_empty())),
    ))
}
