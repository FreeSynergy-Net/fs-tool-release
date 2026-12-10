//! Pattern: Specification (command of the gate `english-names`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use super::baseline::{compare, declared_kinds, parse, render, Entry, Report};
use super::kinds::all_kinds;
use super::words::{Data, BASELINE_FILE};

const BASELINE_PATH: &str = "data/english-names-baseline.tsv";

#[derive(Args, Debug)]
pub struct EnglishNamesArgs {
    /// The checkout to scan.
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// Directory of the three data files (default: `<dir>/data`).
    #[arg(long)]
    data: Option<PathBuf>,
    /// Write the baseline from the names found now (documented way to make the first list; afterwards it may only shrink).
    #[arg(long)]
    write_baseline: bool,
    /// The baseline may only shrink compared with the one of `origin/main` (`git show` in `dir`); rc 1 when it grew.
    #[arg(long)]
    list_ratchet: bool,
}

/// Scan `root` and compare with the data.
///
/// # Errors
/// A file cannot be read or a data file is bad.
pub fn check(root: &Path, data: &Data) -> Result<Report, String> {
    let mut current = BTreeMap::new();
    for kind in all_kinds() {
        for n in kind.names(root)? {
            if !data.glossary.german_tokens(&n.text, &data.allow).is_empty() {
                current
                    .entry(Entry {
                        kind: kind.label().to_string(),
                        name: n.text,
                    })
                    .or_insert(n.place);
            }
        }
    }
    let findings = compare(&current, &data.baseline_text)?;
    Ok(Report { current, findings })
}

#[must_use]
pub fn run(a: &EnglishNamesArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("fs-release check-english-names: {e}");
            2
        }
    }
}

fn go(a: &EnglishNamesArgs) -> Result<i32, String> {
    if !a.dir.is_dir() {
        return Err(format!("{} is not a directory", a.dir.display()));
    }
    let dir = a.data.clone().unwrap_or_else(|| a.dir.join("data"));
    let data = Data::load(&dir)?;
    let report = check(&a.dir, &data)?;
    if a.write_baseline {
        let path = dir.join(BASELINE_FILE);
        fs::write(&path, render(&report.current))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "english-names: wrote {} entries to {}",
            report.current.len(),
            path.display()
        );
        return Ok(0);
    }
    if a.list_ratchet {
        return ratchet(&a.dir, &data.baseline_text);
    }
    for f in &report.findings {
        println!("red: [english-names] {}", f.0);
    }
    println!(
        "english-names: {} German names in the baseline stock, {} findings",
        report.current.len(),
        report.findings.len()
    );
    Ok(i32::from(!report.findings.is_empty()))
}

fn ratchet(dir: &Path, now: &str) -> Result<i32, String> {
    let Some(old) = crate::program_code::git_show(dir, BASELINE_PATH)? else {
        println!("english-names: no baseline on origin/main yet, nothing to compare");
        return Ok(0);
    };
    let old_text = old;
    let old: std::collections::BTreeSet<Entry> = parse(&old_text)?.into_iter().collect();
    let mut declared = declared_kinds(&old_text);
    declared.extend(old.iter().map(|e| e.kind.clone())); // an old baseline without the `# kinds:` line
    let added: Vec<Entry> = parse(now)?
        .into_iter()
        // a kind the old baseline did not declare is introduced by this change: its first list may enter once
        .filter(|e| !old.contains(e) && declared.contains(&e.kind))
        .collect();
    for e in &added {
        println!(
            "red: [english-names] baseline grew: ({}) `{}` is not on origin/main",
            e.kind, e.name
        );
    }
    Ok(i32::from(!added.is_empty()))
}
