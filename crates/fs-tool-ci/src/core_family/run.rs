//! Pattern: Command (the arguments and the run of `check-core-family`).

use std::path::PathBuf;

use clap::Args;

use super::data::Data;
use super::scan::findings;

/// Arguments of `check-core-family`.
#[derive(Args, Debug, Clone)]
pub struct CoreFamilyArgs {
    /// The repository name (`fs-core-types`); only the listed families are judged.
    #[arg(long)]
    pub repo: String,
    /// The checkout.
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
}

/// Runs the gate.
#[must_use]
pub fn run(a: &CoreFamilyArgs) -> i32 {
    let data = match Data::shipped() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("check-core-family: {e}");
            return 2;
        }
    };
    if !data.applies(&a.repo) {
        println!(
            "core-family: {} is not a repo of the new core: not judged",
            a.repo
        );
        return 0;
    }
    match findings(&data, &a.dir) {
        Err(e) => {
            eprintln!("check-core-family: cannot read {e}");
            2
        }
        Ok(f) if f.is_empty() => {
            println!(
                "core-family: {}: no crate of the old families in the crate tree",
                a.repo
            );
            0
        }
        Ok(f) => {
            for line in &f {
                println!("core-family: red: {line} (a repo of the new core holds no fs-kernel-* and no fs-lib-* crate)");
            }
            1
        }
    }
}
