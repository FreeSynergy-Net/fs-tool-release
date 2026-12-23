//! Pattern: Registry (the platform rows of `data/platforms.toml`, read once; the matrix, the required checks and their comparison are views over the same rows).
//!
//! `fs-release platforms --print-matrix` prints the rows as the JSON matrix of the plan job; `--required-checks` prints the check names the branch
//! protection must require (every row with `gate = "land"`); `--required-checks --have FILE` compares them with the contexts a repo has now (a JSON
//! array of strings): rc 1 = a required check missing or an old one left (CUT-ci-per-platform, section 1). Nothing here writes to GitHub.

use std::path::PathBuf;

use clap::Args;
use serde::{Deserialize, Serialize};

const ROWS: &str = include_str!("../../../data/platforms.toml");

#[derive(Deserialize)]
struct File {
    check_name: String,
    platform: Vec<Row>,
}

/// One platform row.
#[derive(Deserialize, Serialize, Clone)]
pub struct Row {
    pub name: String,
    pub os: String,
    pub runner: String,
    pub family: String,
    pub gate: String,
    pub why: String,
}

/// Arguments of `platforms`.
#[derive(Args, Clone)]
pub struct PlatformsArgs {
    /// The rows as the JSON matrix of the plan job.
    #[arg(long, conflicts_with = "required_checks")]
    print_matrix: bool,
    /// The check names the branch protection requires (one per line).
    #[arg(long)]
    required_checks: bool,
    /// With --required-checks: the contexts a repo requires now (a JSON array of strings); rc 1 when they differ.
    #[arg(long, requires = "required_checks")]
    have: Option<PathBuf>,
}

fn load() -> Result<File, String> {
    let f: File = toml::from_str(ROWS).map_err(|e| format!("data/platforms.toml: {e}"))?;
    for r in &f.platform {
        if !["land", "tag", "optional"].contains(&r.gate.as_str()) {
            return Err(format!("{}: gate must be land, tag or optional", r.name));
        }
    }
    Ok(f)
}

/// The required check names of the rows that must be green to land.
#[must_use]
pub fn required(template: &str, rows: &[Row]) -> Vec<String> {
    let mut names: Vec<String> = rows
        .iter()
        .filter(|r| r.gate == "land")
        .map(|r| template.replace("{name}", &r.name))
        .collect();
    names.sort();
    names
}

/// Lines that say how `have` differs from `want` (empty = equal).
#[must_use]
pub fn differences(want: &[String], have: &[String]) -> Vec<String> {
    let missing = want
        .iter()
        .filter(|w| !have.contains(w))
        .map(|w| format!("missing: {w}"));
    let extra = have
        .iter()
        .filter(|h| !want.contains(h))
        .map(|h| format!("not in the rows: {h}"));
    missing.chain(extra).collect()
}

fn run_inner(a: &PlatformsArgs) -> Result<i32, String> {
    let f = load()?;
    if a.print_matrix {
        println!(
            "{}",
            serde_json::to_string(&f.platform).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    let want = required(&f.check_name, &f.platform);
    let Some(file) = &a.have else {
        for w in &want {
            println!("{w}");
        }
        return Ok(0);
    };
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut have: Vec<String> =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    have.sort();
    let diff = differences(&want, &have);
    for d in &diff {
        println!("{d}");
    }
    Ok(i32::from(!diff.is_empty()))
}

#[must_use]
/// Runs the command; rc 0 = ok, 1 = the required checks differ, 2 = bad input.
pub fn run(a: &PlatformsArgs) -> i32 {
    run_inner(a).unwrap_or_else(|e| {
        eprintln!("platforms: {e}");
        2
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_load_and_linux_and_windows_must_land() {
        let f = load().expect("rows");
        let names = required(&f.check_name, &f.platform);
        assert_eq!(names, vec!["platform / linux", "platform / windows"]);
    }

    #[test]
    fn a_missing_and_an_old_check_are_both_said() {
        let want = vec![
            "platform / linux".to_owned(),
            "platform / windows".to_owned(),
        ];
        let have = vec!["platform / linux".to_owned(), "windows".to_owned()];
        let d = differences(&want, &have);
        assert_eq!(
            d,
            vec!["missing: platform / windows", "not in the rows: windows"]
        );
        assert_eq!(differences(&want, &want), Vec::<String>::new());
    }
}
