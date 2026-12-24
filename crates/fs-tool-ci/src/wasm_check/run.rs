//! Pattern: Command (reads the data, the checkout and the packages, runs cargo check per listed package, prints the count).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args;

use super::data::Data;
use super::scan::os_hits;

const DATA: &str = include_str!("../../../../data/wasm-crates.toml");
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
                if name != "target" && name != ".git" {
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

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

fn cargo_check(cargo: &Path, root: &Path, package: &str) -> bool {
    Command::new(cargo)
        .current_dir(root)
        .args(["check", "--locked", "--target", TARGET, "-p", package])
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
    let mine: Vec<_> = data.listed.iter().filter(|l| l.repo == args.repo).collect();
    println!(
        "wasm: {} listed, {} exceptions",
        data.listed.len(),
        data.exception.len()
    );
    if mine.is_empty() {
        println!("wasm: no listed package in {}, skipped", args.repo);
        return 0;
    }
    let known = packages(&args.dir);
    let mut red = false;
    for l in mine {
        let Some((_, folder)) = known.iter().find(|(n, _)| *n == l.package) else {
            println!("wasm: RED {} is listed for {} but is no package of the checkout (renamed or gone?)", l.package, l.repo);
            red = true;
            continue;
        };
        if data.is_exception(&l.repo, &l.package) {
            println!("wasm: exception {} (counted, not checked)", l.package);
            continue;
        }
        if !cargo_check(&args.cargo, &args.dir, &l.package) {
            println!("wasm: RED {} does not compile for {TARGET}", l.package);
            red = true;
        }
        let mut files = Vec::new();
        rust_files(&folder.join("src"), &mut files);
        for f in files {
            for (n, tok) in os_hits(&fs::read_to_string(&f).unwrap_or_default()) {
                println!(
                    "wasm: RED {} line {n}: OS token `{tok}` outside a cfg item",
                    f.display()
                );
                red = true;
            }
        }
        if !red {
            println!("wasm: ok {}", l.package);
        }
    }
    i32::from(red)
}
