//! Pattern: Strategy (the toolchain pin of `gates_pin_toolchain`, ported: the rustc of PATH is the pinned one, or the pinned toolchain folder goes in front of PATH).
//!
//! CARGO, RUSTC and RUSTDOC of the caller are removed (they would pick another toolchain). Nothing is ever installed. Not found: rc 1 with the install
//! command when the mode needs the pin (`--like-ci`, `--audit`, `--no-test`); the standard mode goes on.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use super::environment::{is_program, Environment};

const TOOLS: [&str; 7] = [
    "cargo",
    "rustc",
    "rustdoc",
    "cargo-clippy",
    "clippy-driver",
    "cargo-fmt",
    "rustfmt",
];

fn rustc_is(environment: &Environment, rustc: &str, pin: &str, cwd: &Path) -> (bool, String) {
    let mut probe = environment.clone();
    probe.set("RUSTUP_AUTO_INSTALL", "0");
    let out = probe.capture(rustc, &["--version"], cwd);
    let have = if out.ok() {
        out.stdout.trim().to_string()
    } else {
        String::new()
    };
    (have.starts_with(&format!("rustc {pin} ")), have)
}

fn rustup_home(environment: &Environment) -> PathBuf {
    environment.non_empty("RUSTUP_HOME").map_or_else(
        || {
            PathBuf::from(
                environment
                    .non_empty("HOME")
                    .unwrap_or_else(|| "/nonexistent".into()),
            )
            .join(".rustup")
        },
        PathBuf::from,
    )
}

/// Makes the pinned toolchain the one of PATH. Err = the run stops with rc 1 (the text is printed).
///
/// # Errors
/// When `required` and the pinned toolchain is not installed.
pub fn pin(pin: &str, required: bool, environment: &mut Environment, cwd: &Path) -> Result<(), ()> {
    for key in ["CARGO", "RUSTC", "RUSTDOC"] {
        environment.unset(key);
    }
    let (right, have) = rustc_is(environment, "rustc", pin, cwd);
    if right {
        return Ok(());
    }
    let folder = rustup_home(environment).join("toolchains");
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = fs::read_dir(&folder) {
        candidates.extend(
            entries
                .filter_map(Result::ok)
                .filter(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with(&format!("{pin}-"))
                })
                .map(|e| e.path().join("bin")),
        );
    }
    candidates.sort();
    for bin in candidates {
        if !TOOLS.iter().all(|t| is_program(&bin.join(t))) {
            continue;
        }
        let rustc = bin.join("rustc").display().to_string();
        if rustc_is(environment, &rustc, pin, cwd).0 {
            let path = environment.value("PATH").unwrap_or_default();
            let joined =
                env::join_paths(std::iter::once(bin.clone()).chain(env::split_paths(&path)))
                    .map_or(path, |p| p.to_string_lossy().into_owned());
            environment.set("PATH", joined);
            println!(
                "gates: toolchain {pin} of RUST_VERSION taken from {}",
                bin.display()
            );
            return Ok(());
        }
    }
    if !required {
        return Ok(());
    }
    let have = if have.is_empty() {
        "none".to_string()
    } else {
        have
    };
    eprintln!("gates FAILED: the toolchain {pin} that CI pins (RUST_VERSION) is not installed here (rustc of PATH: {have}); --like-ci/--audit never runs with another one. Install it once (rustup-init: dnf package rustup; own CARGO_HOME, so no rustup proxy replaces the system cargo):");
    eprintln!("  CARGO_HOME=\"$HOME/.rustup/installer\" rustup-init -y --no-modify-path --profile minimal --default-toolchain {pin} -c clippy -c rustfmt");
    Err(())
}
