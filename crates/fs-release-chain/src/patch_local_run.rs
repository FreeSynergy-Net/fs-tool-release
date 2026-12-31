//! Pattern: Facade: the command `patch-local` (arguments and the pure core are in `patch_local.rs`): writes the file and prints what it patched.

use crate::patch_local::{
    find_linked, in_work_tree, render, wanted, PatchLocalArgs, RootsFile, ROOTS,
};
use std::fs;
use std::path::Path;

/// `patch-local`: writes the file and prints the crates it patched (crate and folder), what stays on the index and one line (DONE); RED (exit 1) for a bad folder or output path.
pub(crate) fn run(args: &PatchLocalArgs) -> i32 {
    let folder = match fs::canonicalize(&args.folder) {
        Ok(f) if f.join("Cargo.toml").is_file() => f,
        _ => {
            println!(
                "RED patch-local {} is no crate or repo folder (no Cargo.toml)",
                args.folder.display()
            );
            return 1;
        }
    };
    // the parent folder name too, so two checkouts of one name (two sessions) write two files
    let part = |p: Option<&Path>| {
        p.and_then(Path::file_name)
            .map_or_else(|| "x".to_owned(), |n| n.to_string_lossy().into_owned())
    };
    let name = format!("{}-{}", part(folder.parent()), part(Some(&folder)));
    let data = match toml::from_str::<RootsFile>(ROOTS) {
        Ok(d) => d,
        Err(e) => {
            println!("RED patch-local the roots data does not parse: {e}");
            return 1;
        }
    };
    let out = args
        .out
        .clone()
        .unwrap_or_else(|| data.out_folder.join(format!("patch-local-{name}.toml")));
    let out = if out.is_absolute() {
        out
    } else {
        std::env::current_dir().unwrap_or_default().join(out)
    };
    // the parent is resolved (symlinks) before the work-tree walk: a link into a repo does not hide it
    let out = match (out.parent().map(fs::canonicalize), out.file_name()) {
        (Some(Ok(parent)), Some(file)) => parent.join(file),
        _ => out,
    };
    if in_work_tree(&out) {
        println!(
            "RED patch-local the output {} is inside a git work tree: a path patch is never committed, choose a place outside",
            out.display()
        );
        return 1;
    }
    let (roots, depth) = if args.roots.is_empty() {
        (data.roots, data.depth)
    } else {
        (args.roots.clone(), 3)
    };
    // the repo records first: a crate of a named repo is taken from the checkout that carries that record (a faulty record is said, never silently skipped)
    let linked = match crate::repo_links::shipped_scan() {
        Ok(scan) => {
            for finding in &scan.findings {
                println!("finding repo record {finding}");
            }
            crate::repo_links::linked_paths(&scan)
        }
        Err(why) => {
            println!("RED patch-local {why}");
            return 1;
        }
    };
    let found = find_linked(&wanted(&folder), &roots, depth, &linked);
    if let Err(e) = fs::write(&out, render(&found)) {
        println!("RED patch-local cannot write {}: {e}", out.display());
        return 1;
    }
    for (name, dir) in &found.patched {
        println!("patched {name}: {}", dir.display());
    }
    for (name, dirs) in &found.ambiguous {
        let list: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
        println!("ambiguous {name}: {} (stays on the index)", list.join(", "));
    }
    for name in &found.refused {
        println!(
            "refused {name}: its checkout path holds a control character (stays on the index)"
        );
    }
    for name in &found.missing {
        println!("missing {name} (stays on the index)");
    }
    println!(
        "DONE patch-local {} crate(s) patched, {} missing, {} ambiguous -> {}",
        found.patched.len(),
        found.missing.len(),
        found.ambiguous.len(),
        out.display()
    );
    0
}
