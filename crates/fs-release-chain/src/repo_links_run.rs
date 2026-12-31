//! Pattern: Facade: the command `repo-links` (the scan is in `repo_links.rs`, the view in `repo_links_view.rs`): prints what it found or made.

use crate::repo_links::{shipped_scan, RepoLinksArgs, What};
use crate::repo_links_view::view;

/// `repo-links check` and `repo-links view`: exit 0 DONE (findings are printed, never silent), 1 RED.
pub(crate) fn run(args: &RepoLinksArgs) -> i32 {
    let scan = match shipped_scan() {
        Ok(s) => s,
        Err(why) => {
            println!("RED repo-links {why}");
            return 1;
        }
    };
    for finding in &scan.findings {
        println!("finding {finding}");
    }
    match &args.what {
        What::Check => {
            for f in &scan.repos {
                println!(
                    "{} ({}): {}",
                    f.record.display,
                    f.record.name,
                    f.path.display()
                );
            }
            println!(
                "DONE repo-links {} repos found, {} findings",
                scan.repos.len(),
                scan.findings.len()
            );
            0
        }
        What::View { folder } => match view(&scan, folder) {
            Ok(done) => {
                for (display, target) in &done.linked {
                    println!("linked {display}: {}", target.display());
                }
                for name in &done.removed {
                    println!("removed {name} (no longer found)");
                }
                println!(
                    "DONE repo-links {} links in {}",
                    done.linked.len(),
                    folder.display()
                );
                0
            }
            Err(why) => {
                println!("RED repo-links {why}");
                1
            }
        },
    }
}
