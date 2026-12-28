//! Pattern: Command (the arguments and the run of `check-frontend-isolation`).

use std::path::PathBuf;

use clap::Args;

use super::data::Data;
use super::scan::findings;

/// Arguments of `check-frontend-isolation`.
#[derive(Args, Debug, Clone)]
pub struct IsolationArgs {
    /// The checkout.
    #[arg(long, default_value = ".")]
    pub dir: PathBuf,
}

/// Runs the lint.
#[must_use]
pub fn run(a: &IsolationArgs) -> i32 {
    let data = match Data::shipped() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("check-frontend-isolation: {e}");
            return 2;
        }
    };
    match findings(&data, &a.dir) {
        Err(e) => {
            eprintln!("check-frontend-isolation: cannot read {e}");
            2
        }
        Ok(f) if f.is_empty() => {
            println!("frontend-isolation: no backend crate depends on a frontend crate");
            0
        }
        Ok(f) => {
            for line in &f {
                println!("frontend-isolation: red: {line} (frontend -> backend, never back: CLAUDE-2-design section 7)");
            }
            1
        }
    }
}
