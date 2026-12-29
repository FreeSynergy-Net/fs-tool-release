//! The check leg of every repo: a listed cfg that the repo sets itself is red (the fake must never reach a release build).

use std::fs;
use std::path::Path;

fn word_at(text: &str, name: &str) -> bool {
    let b = text.as_bytes();
    text.match_indices(name).any(|(i, _)| {
        let before = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let after = b
            .get(i + name.len())
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
        before && after
    })
}

/// Every file below `dir` except `target` and `.git`, and apart from them the symbolic links: a link is never followed (a loop must not recurse, a link out of the checkout
/// is not read), but cargo and the runner DO follow one, so a link to a folder and a link at a watched path are themselves a finding (a link to any other file is not).
fn walk(dir: &Path, files: &mut Vec<std::path::PathBuf>, links: &mut Vec<std::path::PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for e in read.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let p = e.path();
        let name = e.file_name();
        let name = name.to_string_lossy();
        if kind.is_symlink() {
            links.push(p);
        } else if kind.is_dir() {
            if name != "target" && name != ".git" {
                walk(&p, files, links);
            }
        } else {
            files.push(p);
        }
    }
}

/// Is `rel` (relative to the checkout, `/` spelled) a file the check watches?
fn watched(rel: &str) -> bool {
    let fname = rel.rsplit('/').next().unwrap_or_default();
    rel.ends_with(".cargo/config.toml")
        || rel.ends_with(".cargo/config")
        || fname == "build.rs"
        || fname == "Cargo.toml"
        || (rel.starts_with(".github/") && (fname.ends_with(".yml") || fname.ends_with(".yaml")))
}

/// The findings (`path:line: reason`) for the listed `names` in the checkout `root`:
/// 1. `.cargo/config(.toml)` names a listed cfg at all; 2. a `build.rs` names it beside `rustc-cfg`; 3. a manifest names it on a `rustflags` line;
/// 4. a workflow or action under `.github` names it beside `RUSTFLAGS` or `--cfg`.
/// Limit, said honestly: a build script is found by its name `build.rs` only; one named by `build = "..."` in a manifest (any other file name) is not read, and a cfg that
/// a dependency or an environment variable of the runner sets is not seen here (the workflow test and the review of the callers cover the workflows of the tool).
#[must_use]
pub fn findings(root: &Path, names: &[String]) -> Vec<String> {
    let mut files = Vec::new();
    let mut links = Vec::new();
    walk(root, &mut files, &mut links);
    files.sort();
    links.sort();
    let mut out = Vec::new();
    for l in links {
        let rel = l
            .strip_prefix(root)
            .unwrap_or(&l)
            .to_string_lossy()
            .replace('\\', "/");
        // a link to a FOLDER (cargo follows it: a linked `.cargo`, `.github` or crate folder brings its config, build script or manifest in unseen) or a link at a watched path
        let to_folder = fs::metadata(&l).is_ok_and(|m| m.is_dir());
        if to_folder || watched(&rel) {
            let what = if to_folder {
                "a folder"
            } else {
                "a watched file"
            };
            out.push(format!("{rel}:1: {what} is a symbolic link (cargo and the runner follow it, the check does not): the target could set a listed cfg"));
        }
    }
    for p in files {
        let rel = p
            .strip_prefix(root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let cargo_cfg = rel.ends_with(".cargo/config.toml") || rel.ends_with(".cargo/config");
        let build_rs = fname == "build.rs";
        let manifest = fname == "Cargo.toml";
        let github =
            rel.starts_with(".github/") && (fname.ends_with(".yml") || fname.ends_with(".yaml"));
        if !(cargo_cfg || build_rs || manifest || github) {
            continue;
        }
        let Ok(text) = fs::read_to_string(&p) else {
            continue;
        };
        for (n, line) in text.lines().enumerate() {
            for name in names.iter().filter(|name| word_at(line, name)) {
                let why = if cargo_cfg {
                    Some("a cargo config names the cfg")
                } else if build_rs && line.contains("rustc-cfg") {
                    Some("a build script switches the cfg on (rustc-cfg)")
                } else if manifest && line.contains("rustflags") {
                    Some("a manifest sets rustflags with the cfg")
                } else if github && (line.contains("RUSTFLAGS") || line.contains("--cfg")) {
                    Some("a workflow sets the cfg")
                } else {
                    None
                };
                if let Some(why) = why {
                    out.push(format!(
                        "{rel}:{}: {why}: {name} is only ever set by the gate of the tool",
                        n + 1
                    ));
                }
            }
        }
    }
    out
}
