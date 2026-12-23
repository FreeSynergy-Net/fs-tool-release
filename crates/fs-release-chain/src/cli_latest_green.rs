//! Pattern: Facade (`latest-green`: the commits of `origin/main` newest first, each asked with the step `all-green-main`; read only).

use clap::Args;

use crate::args::Common;
use crate::cli::start;
use fs_tool_sys::sys::{Cmd, Runner, SystemClock, SystemRunner};

/// The newest commit of `origin/main` whose runs on main are ALL green (the pin a caller may take); read only.
#[derive(Args)]
pub struct LatestGreenArgs {
    /// How many commits of main (first parent, newest first) are looked at.
    #[arg(long, default_value_t = 10)]
    pub limit: usize,
    #[command(flatten)]
    pub common: Common,
}

/// `latest-green`: the commits of `origin/main` newest first, each asked with `all-green-main`; the first green one is the pin a caller may take.
pub(crate) fn run(c: &Common, limit: usize) -> i32 {
    let c = crate::cli_paths::absolute(c);
    let runner = SystemRunner::default();
    let clock = SystemClock::new();
    let cmd = Cmd {
        program: "git".into(),
        args: [
            "rev-list",
            "--first-parent",
            "-n",
            &limit.to_string(),
            "origin/main",
        ]
        .iter()
        .map(|a| (*a).into())
        .collect(),
        cwd: Some(c.repo_dir.clone()),
        ..Cmd::default()
    };
    let listed = match runner.run(&cmd) {
        Ok(o) if o.ok() => o.stdout,
        Ok(o) => {
            println!(
                "RED latest-green git rev-list origin/main failed: {}",
                o.stderr.trim()
            );
            return 1;
        }
        Err(e) => {
            println!("RED latest-green git rev-list origin/main failed: {e}");
            return 1;
        }
    };
    let shas: Vec<&str> = listed
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut why = String::new();
    for sha in &shas {
        let mut one = c.clone();
        one.head = Some((*sha).to_string());
        // reading the runs is a shared-reach look, never more
        one.reach = "shared".into();
        let (outcome, _, _) = start(&one, Some("all-green-main".into()), &runner, &clock);
        if outcome.code() == 0 {
            println!("DONE latest-green {sha} (newest of the last {} commits of origin/main with every run on main green)", shas.len());
            return 0;
        }
        if why.is_empty() {
            why = format!(
                "newest commit {}: {}",
                &sha[..sha.len().min(8)],
                outcome.line_with("")
            );
        }
    }
    println!(
        "RED latest-green none of the last {} commits of origin/main has every run on main green ({why})",
        shas.len()
    );
    1
}
