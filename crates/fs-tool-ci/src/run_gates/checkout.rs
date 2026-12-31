//! Pattern: Value Object readers (the facts of the checkout itself, ported from gates.sh and `lib_gates_list.sh`: root layout, `gates_rust_files`, msrv and floor, windows target).

use std::fs;
use std::path::{Path, PathBuf};

use super::environment::Environment;
use super::subject::{Layout, RustFiles};

/// A name that makes a repo a Rust repo: `Cargo.toml` or `Cargo.lock` in any case, or a `.rs` file.
#[must_use]
pub fn is_rust_file(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    let base = low.rsplit('/').next().unwrap_or(&low);
    base == "cargo.toml"
        || base == "cargo.lock"
        || base
            .rsplit_once('.')
            .is_some_and(|(_, extension)| extension == "rs")
}

fn symlinks_outside(
    root: &Path,
    real_root: &Path,
    folder: &Path,
    found: &mut Vec<String>,
) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path == root.join(".git") {
            continue;
        }
        let meta = fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            if path.is_dir() && !fs::canonicalize(&path).is_ok_and(|p| p.starts_with(real_root)) {
                let relative = path.strip_prefix(root).unwrap_or(&path);
                found.push(format!("symlink-outside: ./{}", relative.display()));
            }
        } else if meta.is_dir() {
            symlinks_outside(root, real_root, &path, found)?;
        }
    }
    Ok(())
}

/// `gates_rust_files`: any Cargo.toml / Cargo.lock (any case) or `*.rs` that git lists (tracked or untracked, not ignored), plus symlinks to folders outside.
#[must_use]
pub fn rust_files(environment: &Environment, root: &Path) -> RustFiles {
    let out = environment.capture(
        "git",
        &["ls-files", "-z", "-co", "--exclude-standard"],
        root,
    );
    if !out.ok() {
        return RustFiles::Failed;
    }
    let mut found: Vec<String> = out
        .stdout
        .split('\0')
        .filter(|n| !n.is_empty() && is_rust_file(n))
        .map(str::to_string)
        .collect();
    let Ok(real_root) = fs::canonicalize(root) else {
        return RustFiles::Failed;
    };
    if symlinks_outside(root, &real_root, root, &mut found).is_err() {
        return RustFiles::Failed;
    }
    found
        .into_iter()
        .next()
        .map_or(RustFiles::None, RustFiles::Found)
}

pub(super) fn layout(root: &Path) -> Layout {
    Layout {
        cargo_toml: root.join("Cargo.toml").is_file(),
        scaffold_toml: root.join("scaffold.toml").is_file(),
        commands_toml: root.join("commands.toml").is_file(),
        sheet_commands_toml: root.join("sheet/commands.toml").is_file(),
        workflows: root.join(".github/workflows").is_dir(),
        lint_workflow: root.join(".github/workflows/lint.yml").is_file(),
    }
}

/// `rust-version` of the root Cargo.toml as the sed of gates.sh reads it: the dotted number between the first two quotes, else the whole line.
#[must_use]
pub fn msrv_of(manifest: &str) -> Option<String> {
    let line = manifest.lines().find(|l| {
        l.strip_prefix("rust-version")
            .is_some_and(|r| r.trim_start_matches([' ', '\t']).starts_with('='))
    })?;
    let value = line.split_once('"').and_then(|(_, rest)| {
        let number: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        rest[number.len()..].starts_with('"').then_some(number)
    });
    Some(value.unwrap_or_else(|| line.to_string())).filter(|v| !v.is_empty())
}

/// `floor = "<version>"` of data/msrv.toml.
#[must_use]
pub fn floor_of(text: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let rest = l
            .strip_prefix("floor")?
            .trim_start()
            .strip_prefix('=')?
            .trim_start()
            .strip_prefix('"')?;
        let number: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        rest[number.len()..].starts_with('"').then_some(number)
    })
}

pub(super) fn windows_target(environment: &Environment, root: &Path) -> Option<String> {
    let out = environment.capture("rustc", &["--print", "sysroot"], root);
    let sysroot = PathBuf::from(out.stdout.trim());
    ["x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"]
        .into_iter()
        .find(|t| out.ok() && sysroot.join("lib/rustlib").join(t).is_dir())
        .map(str::to_string)
}

/// `gates_has_windows_cfg`: Rust code behind a Windows cfg (`git grep` over the tracked `*.rs`).
pub(super) fn has_windows_cfg(environment: &Environment, root: &Path) -> bool {
    environment
        .capture(
            "git",
            &[
                "grep",
                "-qE",
                "cfg\\(.*windows|target_os *= *\"windows\"",
                "--",
                "*.rs",
            ],
            root,
        )
        .ok()
}
