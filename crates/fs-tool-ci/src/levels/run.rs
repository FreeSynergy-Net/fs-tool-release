//! Pattern: Command (the arguments and the run of `check-levels`).

use std::path::PathBuf;

use clap::Args;

use super::data::{loosened, Data, Kind, LIST_PATH};
use super::scan::{findings, Finding};
use crate::program_code::git_show;
use crate::repo_graph::Data as Graph;

/// Arguments of `check-levels`.
#[derive(Args, Debug, Clone)]
pub struct LevelsArgs {
    /// The repository name (`fs-core-object`); only repos of `data/repo-graph.toml` are judged.
    #[arg(long, required_unless_present = "list_ratchet")]
    pub repo: Option<String>,
    /// The checkout.
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
    /// Print the stock lines of today's findings as TOML (to fill `data/levels.toml`: owner and card are to be written by hand) and stop.
    #[arg(long, conflicts_with = "list_ratchet")]
    pub print_stock: bool,
    /// Compare the list of `dir` (a checkout of this tool) with `origin/main`: the stock may only shrink.
    #[arg(long)]
    pub list_ratchet: bool,
}

/// Runs the gate; rc 0 green (information level prints findings), 1 red, 2 bad input.
#[must_use]
pub fn run(a: &LevelsArgs) -> i32 {
    match go(a) {
        Ok(rc) => rc,
        Err(e) => {
            eprintln!("check-levels: {e}");
            2
        }
    }
}

fn ratchet(a: &LevelsArgs) -> Result<i32, String> {
    let new =
        Data::parse(&std::fs::read_to_string(a.dir.join(LIST_PATH)).map_err(|e| e.to_string())?)?;
    let Some(base) = git_show(&a.dir, LIST_PATH)? else {
        println!("levels: ratchet: no {LIST_PATH} on origin/main yet, first list");
        return Ok(0);
    };
    let rows = loosened(
        &Data::parse(&base).map_err(|e| format!("baseline: {e}"))?,
        &new,
    );
    for r in &rows {
        println!("red: [levels-ratchet] {r}");
    }
    println!("levels: ratchet {} finding(s)", rows.len());
    Ok(i32::from(!rows.is_empty()))
}

fn go(a: &LevelsArgs) -> Result<i32, String> {
    if a.list_ratchet {
        return ratchet(a);
    }
    let data = Data::shipped()?;
    let graph = Graph::shipped()?;
    let repo = a.repo.clone().unwrap_or_default();
    if !graph.judges(&repo) {
        println!("levels: {repo} is not a repo of the new core: not judged");
        return Ok(0);
    }
    let found = findings(&data, &graph, &repo, &a.dir).map_err(|e| format!("cannot read {e}"))?;
    if a.print_stock {
        for f in found.iter().filter(|f| !is_accepted(&data, &repo, f)) {
            println!(
                "[[stock]]\nrepo = \"{repo}\"\ncrate = \"{}\"\nkind = \"{}\"\ntarget = \"{}\"\nowner = \"\"\ncard = \"\"  # first hit {}\n",
                f.krate,
                f.kind.word(),
                f.target,
                f.place
            );
        }
        return Ok(0);
    }
    let (lines, rc) = judge(&data, &repo, &found);
    for l in &lines {
        println!("{l}");
    }
    Ok(rc)
}

/// An edge of a declared composition root is by design.
fn is_accepted(data: &Data, repo: &str, f: &Finding) -> bool {
    f.kind == Kind::SkipEdge && data.is_root(repo, &f.krate)
}

/// The report lines and the exit code for the findings of one repo: a finding outside the roots and the stock is `information` or, at level `red`, rc 1.
#[must_use]
pub fn judge(data: &Data, repo: &str, found: &[Finding]) -> (Vec<String>, i32) {
    let (mut new, mut kept, mut accepted) = (0, 0, 0);
    let mut lines = Vec::new();
    for f in found {
        let what = format!(
            "{} {} {} ({}, layer {}) at {}",
            f.krate,
            f.kind.word(),
            f.target,
            f.target_repo,
            f.target_layer,
            f.place
        );
        if is_accepted(data, repo, f) {
            accepted += 1;
            lines.push(format!("levels: accepted root edge: {what}"));
        } else if let Some(s) = data.stock_of(repo, &f.krate, f.kind, &f.target) {
            kept += 1;
            lines.push(format!(
                "levels: stock: {what}: owner {} ({})",
                s.owner, s.card
            ));
        } else {
            new += 1;
            lines.push(format!("levels: {}: {what}: not in the stock", data.level));
        }
    }
    for s in data.stock.iter().filter(|s| s.repo == repo) {
        if !found
            .iter()
            .any(|f| f.krate == s.name && f.kind == s.kind && f.target == s.target)
        {
            lines.push(format!(
                "levels: gone: {} {} {} is not found any more: delete its stock line",
                s.name,
                s.kind.word(),
                s.target
            ));
        }
    }
    lines.push(format!(
        "levels: {repo}: {new} new, {kept} in the stock, {accepted} accepted root edge(s)"
    ));
    (lines, i32::from(new > 0 && data.level == "red"))
}
