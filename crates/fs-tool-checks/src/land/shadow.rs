//! Pattern: Adapter (command-line words in, the one report line of the carry proof out; the land script prints it and never obeys it).
//!
//! Arguments: `--repo DIR --old SHA --new SHA --main REF --rows-yes N --rows-needed M --newest-no 0|1 --runs-green 0|1 --guarded-from FILE --guarded-repo NAME`.
//! Every argument is required. The answer is `CARRY` or `NOT-CARRIED <reason>`; a missing or bad argument and a git failure are
//! `NOT-CARRIED` with the reason, never a guess.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Deserialize;

use super::carry_facts::{collect, Known};
use super::carry_proof::{judge, RowFacts};

#[derive(Deserialize)]
struct SecurityList {
    #[serde(rename = "guarded-file", default)]
    guarded_file: Vec<Guarded>,
}

#[derive(Deserialize)]
struct Guarded {
    repo: String,
    path: String,
}

fn value<'a>(args: &'a [String], name: &str) -> Result<&'a str, String> {
    let position = args
        .iter()
        .position(|word| word == name)
        .ok_or_else(|| format!("argument {name} is missing"))?;
    args.get(position + 1)
        .map(String::as_str)
        .ok_or_else(|| format!("argument {name} has no value"))
}

fn number(args: &[String], name: &str) -> Result<usize, String> {
    value(args, name)?
        .parse()
        .map_err(|_| format!("argument {name} is not a number"))
}

fn flag(args: &[String], name: &str) -> Result<bool, String> {
    match value(args, name)? {
        "1" => Ok(true),
        "0" => Ok(false),
        other => Err(format!("argument {name} must be 0 or 1, got {other}")),
    }
}

/// The guarded paths of `repo_name` in the text of the security list.
///
/// # Errors
/// The text is no valid security list.
pub fn guarded_paths(text: &str, repo_name: &str) -> Result<BTreeSet<String>, String> {
    let list: SecurityList = toml::from_str(text).map_err(|error| format!("security list: {error}"))?;
    let full = format!("FreeSynergy-Net/{repo_name}");
    Ok(list
        .guarded_file
        .into_iter()
        .filter(|entry| entry.repo == full)
        .map(|entry| entry.path)
        .collect())
}

fn decide(args: &[String]) -> Result<Result<(), String>, String> {
    let guarded_text = std::fs::read_to_string(value(args, "--guarded-from")?)
        .map_err(|error| format!("security list cannot be read: {error}"))?;
    let guarded = guarded_paths(&guarded_text, value(args, "--guarded-repo")?)?;
    let known = Known {
        rows: RowFacts {
            advisors_with_landable_yes: number(args, "--rows-yes")?,
            advisors_needed: number(args, "--rows-needed")?,
            newest_row_is_no: flag(args, "--newest-no")?,
        },
        new_runs_green: flag(args, "--runs-green")?,
    };
    let repo = PathBuf::from(value(args, "--repo")?);
    let facts = collect(
        &repo,
        value(args, "--old")?,
        value(args, "--new")?,
        value(args, "--main")?,
        &known,
    )?;
    Ok(judge(&facts, &guarded).map_err(|reason| format!("{reason:?}")))
}

/// The one report line. Never fails: every problem is a `NOT-CARRIED` line.
#[must_use]
pub fn report(args: &[String]) -> String {
    match decide(args) {
        Ok(Ok(())) => "CARRY".to_string(),
        Ok(Err(reason)) | Err(reason) => format!("NOT-CARRIED {reason}"),
    }
}
