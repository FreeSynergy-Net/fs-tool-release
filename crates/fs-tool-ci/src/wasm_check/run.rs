//! Pattern: Command (reads the data, the checkout and the packages, runs cargo check per listed package, prints the count).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args;

use super::data::Data;
use super::scan::{default_features, open_modules, os_hits};

const DATA: &str = include_str!("../../../../data/wasm-crates.toml");
const ORG: &str = "FreeSynergy-Net";
const TARGET: &str = "wasm32-unknown-unknown";

/// Arguments of `fs-ci wasm-check`.
#[derive(Args, Debug)]
pub struct WasmCheckArgs {
    /// The repo whose listed packages are checked (its name, like `fs-kernel-interfaces`).
    #[arg(long)]
    repo: String,
    /// The checkout.
    #[arg(long, default_value = ".")]
    dir: PathBuf,
    /// The cargo to run (default: `cargo` on the path).
    #[arg(long, default_value = "cargo")]
    cargo: PathBuf,
    /// Another data file (tests; default: the data of the tool).
    #[arg(long)]
    data: Option<PathBuf>,
    /// The data file of the base (`origin/main`): the ceiling, the exceptions and the tokens may not widen against it (rc 1 = widened).
    #[arg(long)]
    base: Option<PathBuf>,
    /// Ask GitHub whether every repo of the data exists (`gh repo view`); a name that is no repo is red (rc 1).
    #[arg(long)]
    check_names: bool,
    /// The `gh` for `--check-names`.
    #[arg(long, default_value = "gh")]
    gh: PathBuf,
}

/// The package directories of a checkout: `(package name, folder)` for every `Cargo.toml` with a `[package]` name.
fn packages(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !["target", ".git", "tests", "fixtures", "examples", "benches"]
                    .contains(&name.as_str())
                {
                    todo.push(p);
                }
            } else if name == "Cargo.toml" {
                let doc: Option<toml::Table> = fs::read_to_string(&p)
                    .ok()
                    .and_then(|t| toml::from_str(&t).ok());
                if let Some(n) = doc
                    .as_ref()
                    .and_then(|d| d.get("package"))
                    .and_then(|p| p.get("name"))
                    .and_then(toml::Value::as_str)
                {
                    out.push((n.to_string(), dir.clone()));
                }
            }
        }
    }
    out
}

/// The source files of the default build of a package: from `src/lib.rs` (or `main.rs`) along the `mod name;` declarations that no cfg gates.
fn reachable(package_dir: &Path, defaults: &[String]) -> Vec<PathBuf> {
    let src = package_dir.join("src");
    let mut todo: Vec<(PathBuf, PathBuf)> = ["lib.rs", "main.rs"]
        .iter()
        .map(|n| src.join(n))
        .filter(|p| p.is_file())
        .map(|p| (p, src.clone()))
        .collect();
    let mut out = Vec::new();
    while let Some((file, child_dir)) = todo.pop() {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for name in open_modules(&text, defaults) {
            let flat = child_dir.join(format!("{name}.rs"));
            let nested = child_dir.join(&name).join("mod.rs");
            if flat.is_file() {
                todo.push((flat, child_dir.join(&name)));
            } else if nested.is_file() {
                todo.push((nested, child_dir.join(&name)));
            }
        }
        out.push(file);
    }
    out
}

fn repo_exists(gh: &Path, repo: &str) -> bool {
    // gh follows a rename: the answer must carry the asked name, not only an rc 0.
    Command::new(gh)
        .args([
            "repo",
            "view",
            &format!("{ORG}/{repo}"),
            "--json",
            "name",
            "-q",
            ".name",
        ])
        .output()
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == repo)
}

/// Patch mode (`FS_CI_PATCH_MODE=1`, set by the step `Patch by sha` on `unreviewed/*` branches only) of a library with no committed `Cargo.lock`: the lock is made
/// by this run (as the gates do), so `--locked` would only say "cannot create the lock file". Every other run stays `--locked`.
fn needs_fresh_lock(patch_mode: bool, root: &Path) -> bool {
    patch_mode && !root.join("Cargo.lock").is_file()
}

fn cargo_check(cargo: &Path, root: &Path, package: &str) -> bool {
    let mut args = vec!["check"];
    let patch_mode = std::env::var("FS_CI_PATCH_MODE").is_ok_and(|v| v == "1");
    if !needs_fresh_lock(patch_mode, root) {
        args.push("--locked");
    }
    args.extend(["--target", TARGET, "-p", package]);
    Command::new(cargo)
        .current_dir(root)
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

/// Runs the gate; the exit code.
#[must_use]
pub fn run(args: &WasmCheckArgs) -> i32 {
    let text = match &args.data {
        Some(p) => fs::read_to_string(p).unwrap_or_default(),
        None => DATA.to_string(),
    };
    let data = match Data::parse(&text) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("wasm: bad data: {e}");
            return 2;
        }
    };
    if let Some(base) = &args.base {
        let base_text = fs::read_to_string(base).unwrap_or_default();
        let ratchet = Data::parse(&base_text).and_then(|b| data.ratchet_against(&b));
        if let Err(e) = ratchet {
            println!("wasm: RED ratchet: {e}");
            return 1;
        }
    }
    if args.check_names {
        let missing: Vec<&str> = data
            .repos()
            .into_iter()
            .filter(|r| !repo_exists(&args.gh, r))
            .collect();
        for r in &missing {
            println!("wasm: RED {r} is no repo of {ORG}");
        }
        if !missing.is_empty() {
            return 1;
        }
    }
    let mine: Vec<_> = data.listed.iter().filter(|l| l.repo == args.repo).collect();
    println!(
        "wasm: {} listed, {} exceptions, {} pending",
        data.listed.len(),
        data.exception.len(),
        data.pending()
    );
    if mine.is_empty() {
        println!("wasm: no listed package in {}, skipped", args.repo);
        return 0;
    }
    let known = packages(&args.dir);
    let mut red = false;
    for l in mine {
        let mut bad = false;
        let Some((_, folder)) = known.iter().find(|(n, _)| *n == l.package) else {
            println!("wasm: RED {} is listed for {} but is no package of the checkout (renamed or gone?)", l.package, l.repo);
            red = true;
            continue;
        };
        if let Some(why) = &l.pending {
            println!("wasm: pending {} ({why}; counted, not checked)", l.package);
            continue;
        }
        if data.is_exception(&l.repo, &l.package) {
            println!("wasm: exception {} (counted, not checked)", l.package);
            continue;
        }
        if !cargo_check(&args.cargo, &args.dir, &l.package) {
            println!("wasm: RED {} does not compile for {TARGET}", l.package);
            bad = true;
        }
        let manifest = fs::read_to_string(folder.join("Cargo.toml"));
        let defaults = match manifest
            .map_err(|e| e.to_string())
            .and_then(|m| default_features(&m))
        {
            Ok(d) => d,
            Err(e) => {
                println!("wasm: RED {}: {e}", l.package);
                red = true;
                continue;
            }
        };
        for f in reachable(folder, &defaults) {
            for (n, tok) in os_hits(
                &fs::read_to_string(&f).unwrap_or_default(),
                &data.tokens,
                &defaults,
            ) {
                println!(
                    "wasm: RED {} line {n}: OS token `{tok}` outside a cfg item",
                    f.display()
                );
                bad = true;
            }
        }
        if bad {
            red = true;
        } else {
            println!("wasm: ok {}", l.package);
        }
    }
    i32::from(red)
}

#[cfg(test)]
mod tests {
    use super::needs_fresh_lock;

    #[test]
    fn only_patch_mode_without_a_lock_makes_the_lock_itself() {
        let d = tempfile::tempdir().expect("dir");
        assert!(needs_fresh_lock(true, d.path()), "patch mode, no lock");
        assert!(
            !needs_fresh_lock(false, d.path()),
            "a normal run stays --locked"
        );
        std::fs::write(d.path().join("Cargo.lock"), "").expect("lock");
        assert!(
            !needs_fresh_lock(true, d.path()),
            "a committed lock stays --locked"
        );
    }
}
