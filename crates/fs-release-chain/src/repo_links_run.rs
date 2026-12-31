//! Pattern: Facade: the command `repo-links` (the table rules and the view are in `repo_links.rs`): prints what it found or made.

use crate::repo_links::{linked_paths, shipped, view, RepoLinksArgs, What};

/// `repo-links check` and `repo-links view`: exit 0 DONE, 1 RED.
pub(crate) fn run(args: &RepoLinksArgs) -> i32 {
    let (entries, roots) = match shipped() {
        Ok(v) => v,
        Err(faults) => {
            for f in faults {
                println!("RED repo-links {f}");
            }
            return 1;
        }
    };
    match &args.what {
        What::Check => {
            let linked = linked_paths(&entries, &roots);
            for e in &entries {
                match linked.get(&e.name) {
                    Some(p) => println!("{} ({}): {}", e.display, e.name, p.display()),
                    None => println!("{} ({}): no checkout on this machine", e.display, e.name),
                }
            }
            println!(
                "DONE repo-links {} entries, {} checked out",
                entries.len(),
                linked.len()
            );
            0
        }
        What::View { folder } => match view(&entries, &roots, folder) {
            Ok(done) => {
                for (display, target) in &done.linked {
                    println!("linked {display}: {}", target.display());
                }
                for name in &done.missing {
                    println!("missing {name} (no checkout on this machine)");
                }
                for name in &done.removed {
                    println!("removed {name} (no longer in the table)");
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
