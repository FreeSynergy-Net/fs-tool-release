//! Pattern: Command (the arguments and the run of `check-repo-graph`).

use std::path::PathBuf;

use clap::Args;

use super::data::Data;
use super::scan::findings;

/// Arguments of `check-repo-graph`.
#[derive(Args, Debug, Clone)]
pub struct RepoGraphArgs {
    /// The repository name (`fs-core-object`); only repos with a listed prefix are judged.
    #[arg(long)]
    pub repo: String,
    /// The checkout.
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
}

/// Runs the gate.
#[must_use]
pub fn run(a: &RepoGraphArgs) -> i32 {
    let data = match Data::shipped() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("check-repo-graph: {e}");
            return 2;
        }
    };
    if !data.judges(&a.repo) {
        println!(
            "repo-graph: {} is not a repo of the new core: not judged",
            a.repo
        );
        return 0;
    }
    match findings(&data, &a.repo, &a.dir) {
        Err(e) => {
            eprintln!("check-repo-graph: cannot read {e}");
            2
        }
        Ok(f) if f.is_empty() => {
            println!(
                "repo-graph: {}: only lower layers are used and no own crate comes back through the registry",
                a.repo
            );
            0
        }
        Ok(f) => {
            for line in &f {
                println!("repo-graph: red: {line}");
            }
            1
        }
    }
}
