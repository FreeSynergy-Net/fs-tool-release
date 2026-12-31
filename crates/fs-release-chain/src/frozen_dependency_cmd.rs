//! Pattern: Command (`check-frozen-dependency`: the arguments and the run of the gate over one checkout, with the old stock of `data/gate-stock.toml`).

use std::fs;
use std::path::{Path, PathBuf};

use clap::Args;

use crate::frozen_dependency::{check_hits, Hit};
use crate::frozen_repos::FrozenRepos;
use crate::frozen_stock;

/// Arguments of `check-frozen-dependency`.
#[derive(Args)]
pub struct FrozenDependencyArgs {
    /// The checkout of the release sha (the folder with the root `Cargo.toml`).
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
    /// The repo name of the checkout (`fs-kernel-types`): only crates that `data/crate-owners-pinned.toml` gives to THIS repo are its own and never
    /// red. Without it nothing is exempt (a fix release of a frozen repo names itself).
    #[arg(long)]
    pub repo: Option<String>,
    /// The GitHub `repository_id` of the checkout: the stock row is found by it (it stays through a rename); without it by the repo name.
    #[arg(long)]
    pub repo_id: Option<u64>,
    /// Write the stock entry of this checkout (for `data/gate-stock.toml`) to this file instead of judging: taken by the tool over a repo at one moment, never typed
    /// by hand. Needs `--repo` and `--repo-id`.
    #[arg(long)]
    pub stock_out: Option<PathBuf>,
}

/// `check-frozen-dependency`: GREEN (exit 0), RED lines (exit 1), or a bad input (exit 2). Findings of the old stock (`data/gate-stock.toml`) are printed as
/// STOCK lines and do not fail; a place of the stock that is no longer found is printed as GONE (to be struck from the list).
pub(crate) fn run(args: &FrozenDependencyArgs) -> i32 {
    let frozen = match FrozenRepos::shipped() {
        Ok(f) => f,
        Err(e) => {
            println!("RED check-frozen-dependency {e}");
            return 2;
        }
    };
    let hits = match check_hits(&args.dir, &frozen, args.repo.as_deref()) {
        Ok(h) => h,
        Err(e) => {
            println!("RED check-frozen-dependency {e}");
            return 2;
        }
    };
    if let Some(out) = &args.stock_out {
        return write_stock(args, &hits, out);
    }
    let stock = match frozen_stock::shipped_places(args.repo.as_deref(), args.repo_id) {
        Ok(s) => s,
        Err(e) => {
            println!("RED check-frozen-dependency {e}");
            return 2;
        }
    };
    let sorted = frozen_stock::sort(hits, stock.as_ref());
    for h in &sorted.old {
        println!(
            "STOCK check-frozen-dependency {} (old stock, to be removed by its card)",
            h.line
        );
    }
    for (frozen_repo, krate) in &sorted.gone {
        println!("GONE check-frozen-dependency {krate} of {frozen_repo} is no longer found: strike it from data/gate-stock.toml");
    }
    if sorted.new.is_empty() {
        println!(
            "GREEN check-frozen-dependency no new dependency on a frozen repo in {} ({} old)",
            args.dir.display(),
            sorted.old.len()
        );
        return 0;
    }
    for h in &sorted.new {
        println!("RED check-frozen-dependency {}", h.line);
    }
    1
}

/// `--stock-out`: the entry of the checkout, written to a file (exit 0), or a bad input (exit 2).
fn write_stock(args: &FrozenDependencyArgs, hits: &[Hit], out: &Path) -> i32 {
    let (Some(repo), Some(id)) = (&args.repo, args.repo_id) else {
        println!("RED check-frozen-dependency --stock-out needs --repo and --repo-id");
        return 2;
    };
    if hits.iter().any(|h| h.place.is_none()) {
        println!(
            "RED check-frozen-dependency a finding without a place cannot be put into the stock"
        );
        return 2;
    }
    let text = frozen_stock::entry_text(&format!("FreeSynergy-Net/{repo}"), id, hits);
    match fs::write(out, text) {
        Ok(()) => 0,
        Err(e) => {
            println!("RED check-frozen-dependency {}: {e}", out.display());
            2
        }
    }
}
