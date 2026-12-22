//! Pattern: Facade (module data mode: a sheet module is a folder with a root `commands.toml` and NO `Cargo.toml`; its `catalog/commands.json` is generated at package time and never committed, stop rule 3).

use crate::module_commands::emit_with;
use fs_types::describe::PublishedKinds;
use std::path::Path;

const SOURCE: &str = "commands.toml";
const COPY: &str = "catalog/commands.json";

/// Whether the folder is a sheet module: a root `commands.toml`, a `metainfo.xml` (the one version source) and no root `Cargo.toml` (no crate around data).
/// A folder with a `commands.toml` but no metainfo is the old kind (a copy beside it, the version given by `--pkg-version`).
#[must_use]
pub fn is_sheet(folder: &Path) -> bool {
    folder.join(SOURCE).is_file()
        && folder.join("metainfo.xml").is_file()
        && !folder.join("Cargo.toml").exists()
}

/// The folder of the sheet of a HYBRID module repo (a module with natives: the sheet in `sheet/`, Cargo crates beside it, one tag for the repo): `<repo>/sheet` when it is a sheet module
/// (root `commands.toml` + `metainfo.xml` + no Cargo file inside) and the repo has a root `Cargo.toml` and no root `commands.toml`. `None` for a pure sheet module or anything else.
#[must_use]
pub fn hybrid_folder(repo: &Path) -> Option<std::path::PathBuf> {
    let sheet = repo.join("sheet");
    (repo.join("Cargo.toml").is_file() && !repo.join(SOURCE).exists() && is_sheet(&sheet))
        .then_some(sheet)
}

/// The check of a hybrid repo: the sheet folder is checked exactly as a pure sheet module (no `.rs`, no Cargo file inside it, no committed catalog beside it), and NO committed
/// `catalog/commands.json` exists anywhere in the repo (it is generated at package time).
///
/// # Errors
/// A text naming the first finding, or that the repo is no hybrid module.
pub fn check_hybrid(
    repo: &Path,
    given: Option<&str>,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    let sheet = hybrid_folder(repo).ok_or_else(|| {
        format!(
            "{}: no hybrid module (a root Cargo.toml, no root commands.toml, and a sheet module in sheet/)",
            repo.display()
        )
    })?;
    let copies: Vec<String> = repo_files(repo)
        .into_iter()
        .filter(|f| f == COPY || f.ends_with(&format!("/{COPY}")))
        .collect();
    if !copies.is_empty() {
        return Err(format!(
            "a committed generated catalog is in the repo ({}): the catalog is generated from sheet/ at package time (stop rule 3); remove it",
            copies.join(", ")
        ));
    }
    check(&sheet, given, published)
}

/// `commands --hybrid [FOLDER]`: rc 0 and `{"hybrid":true,"sheet":"sheet","version":"x.y.z"}` for a hybrid repo, rc 1 and `{"hybrid":false}` otherwise, rc 2 when the
/// sheet inside is refused. The Cargo gates of a hybrid repo RUN (it has crates); only the catalog comes from `sheet/`.
///
/// # Errors
/// A text when the hybrid repo's sheet is refused.
pub fn answer_hybrid(repo: &Path, out: &mut dyn std::io::Write) -> Result<i32, String> {
    let Some(sheet) = hybrid_folder(repo) else {
        drop(writeln!(out, "{{\"hybrid\":false}}"));
        return Ok(1);
    };
    let loose = carriers(&sheet);
    if !loose.is_empty() {
        return Err(format!(
            "{}: the sheet of a hybrid module has no Cargo.toml, Cargo.lock or .rs file, found: {}",
            sheet.display(),
            loose.join(", ")
        ));
    }
    let v = version(&sheet, None)?;
    drop(writeln!(
        out,
        "{{\"hybrid\":true,\"sheet\":\"sheet\",\"version\":\"{v}\"}}"
    ));
    Ok(0)
}

/// Every file of the repo (paths below it, `/`-separated): by git when the folder is a checkout, else by walking (never `.git`).
fn repo_files(repo: &Path) -> Vec<String> {
    if let Some(files) = listed_by_git(repo) {
        return files;
    }
    let mut out = Vec::new();
    let mut todo = vec![repo.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(list) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in list.flatten() {
            let path = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if e.file_name() != ".git" {
                    todo.push(path);
                }
            } else {
                out.push(
                    path.strip_prefix(repo)
                        .unwrap_or(&path)
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    out
}

/// Whether `name` (lower case) is a Cargo manifest, a lock file or a Rust source.
fn is_carrier(name: &str) -> bool {
    name == "cargo.toml"
        || name == "cargo.lock"
        || Path::new(name)
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("rs"))
}

/// The files of the folder that git knows: tracked or untracked-and-not-ignored (a build folder `target/` that a CI step left is ignored and no carrier). `None` when the folder is not the top of a git checkout.
fn listed_by_git(folder: &Path) -> Option<Vec<String>> {
    let top = std::process::Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let top = std::fs::canonicalize(String::from_utf8_lossy(&top.stdout).trim()).ok()?;
    if top != std::fs::canonicalize(folder).ok()? {
        return None; // inside another repository: its rules are not this folder's
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["ls-files", "-z", "-co", "--exclude-standard"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(
        String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|f| !f.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// Every Cargo manifest, lock file or Rust source in the folder (a carrier crate around data, which a sheet module must not have, stop rule 3): by git when the folder is a checkout
/// (so an ignored `target/` is no finding), else by walking it (`.git` aside).
fn carriers(folder: &Path) -> Vec<String> {
    let mut found: Vec<String> = if let Some(files) = listed_by_git(folder) {
        files
            .into_iter()
            .filter(|f| is_carrier(&f.rsplit('/').next().unwrap_or(f).to_lowercase()))
            .collect()
    } else {
        let mut walked = Vec::new();
        let mut todo = vec![folder.to_path_buf()];
        while let Some(d) = todo.pop() {
            let Ok(list) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in list.flatten() {
                let path = e.path();
                let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
                let name = e.file_name().to_string_lossy().to_lowercase();
                if is_dir && name != ".git" {
                    todo.push(path);
                } else if !is_dir && is_carrier(&name) {
                    walked.push(
                        path.strip_prefix(folder)
                            .unwrap_or(&path)
                            .display()
                            .to_string(),
                    );
                }
            }
        }
        walked
    };
    found.sort();
    found
}

/// The one version of a sheet module: `given` (the tag), else the first `<release version="x.y.z"/>` of `metainfo.xml`. A given one that differs from the metainfo is refused: tag = metainfo = package.
///
/// # Errors
/// A text when no version is found or the two differ.
pub fn version(folder: &Path, given: Option<&str>) -> Result<String, String> {
    let file = folder.join("metainfo.xml");
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let found = text
        .split("<release ")
        .nth(1)
        .and_then(|r| r.split("version=\"").nth(1))
        .and_then(|r| r.split('"').next())
        .filter(|v| crate::form::is_semver(v))
        .map(str::to_owned)
        .ok_or_else(|| format!("{}: no <release version=\"x.y.z\"/>", file.display()))?;
    match given {
        Some(g) if g != found => Err(format!(
            "{}: the version is {found}, but {g} was given: tag, metainfo and package say one version",
            file.display()
        )),
        _ => Ok(found),
    }
}

/// The `catalog/commands.json` text of a sheet module, generated from its `commands.toml` (the same function as `fs-blueprint commands`).
///
/// # Errors
/// A text when the source is unreadable or refused by the sheet rules.
pub fn generate(
    folder: &Path,
    version: &str,
    published: &dyn PublishedKinds,
) -> Result<String, String> {
    let file = folder.join(SOURCE);
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    emit_with(&text, version, published)
}

/// The check of a sheet module: no committed `catalog/commands.json` (it is generated), the source is accepted, and generating twice gives the same bytes.
///
/// # Errors
/// A text naming the first finding.
pub fn check(
    folder: &Path,
    given: Option<&str>,
    published: &dyn PublishedKinds,
) -> Result<(), String> {
    let loose = carriers(folder);
    if !loose.is_empty() {
        return Err(format!(
            "a sheet module has no crate around its data (stop rule 3), but these files are in the folder: {}",
            loose.join(", ")
        ));
    }
    if folder.join(COPY).exists() {
        return Err(format!(
            "{COPY} is committed beside {SOURCE}: a sheet module generates it at package time (stop rule 3); remove the file"
        ));
    }
    let v = version(folder, given)?;
    let first = generate(folder, &v, published)?;
    if first == generate(folder, &v, published)? {
        Ok(())
    } else {
        Err(format!(
            "{SOURCE}: two generations differ (not reproducible)"
        ))
    }
}

/// `commands FOLDER --compare PREVIOUS`: both are sheet modules (a checkout of the previous tag is the second); prints the breaking changes. rc 1 when the contract broke
/// and the new version is not allowed to break (a patch), 0 otherwise (a breaking change with a minor bump is said, not refused).
///
/// # Errors
/// A text when a folder is no sheet module or a sheet is refused.
pub fn compare(
    folder: &Path,
    previous: &Path,
    published: &dyn PublishedKinds,
    out: &mut dyn std::io::Write,
) -> Result<i32, String> {
    let gen = |f: &Path| -> Result<(String, serde_json::Value), String> {
        if !is_sheet(f) {
            return Err(format!("{}: not a sheet module", f.display()));
        }
        let v = version(f, None)?;
        let json = generate(f, &v, published)?;
        Ok((v, serde_json::from_str(&json).map_err(|e| e.to_string())?))
    };
    let ((old_v, old), (new_v, new)) = (gen(previous)?, gen(folder)?);
    let found = crate::module_sheet_compare::breaking(&old, &new);
    for f in &found {
        drop(writeln!(out, "breaking: {f}"));
    }
    if found.is_empty() {
        drop(writeln!(out, "sheet compatible: {old_v} -> {new_v}"));
        return Ok(0);
    }
    if crate::module_sheet_compare::may_break(&old_v, &new_v) {
        if !changelog_says(folder, &new_v) {
            drop(writeln!(out, "error: breaking change {old_v} -> {new_v}, but the CHANGELOG section {new_v} has no `Changed (behaviour):` or `Removed:` line"));
            return Ok(1);
        }
        drop(writeln!(out, "sheet breaking, allowed by the version step {old_v} -> {new_v} and named in the CHANGELOG"));
        return Ok(0);
    }
    drop(writeln!(out, "error: breaking change in a patch release {old_v} -> {new_v}: the minor (0.y) or the major (from 1.0) must go up"));
    Ok(1)
}

/// `commands --sheet [FOLDER]`: THE answer of the tool to "is this a sheet module and which version": rc 0 and one JSON line `{"sheet":true,"version":"x.y.z"}` for a sheet module,
/// rc 1 and `{"sheet":false}` for anything else (no root `commands.toml`, or a root `Cargo.toml`); rc 2 (an error) for a folder that is meant to be one but is refused (no `<release>`
/// in `metainfo.xml`, a carrier crate or Rust file anywhere). `release.yml`, its plan probe and the package probe only ask this.
///
/// # Errors
/// A text when the folder is meant to be a sheet module but is refused.
pub fn answer(folder: &Path, out: &mut dyn std::io::Write) -> Result<i32, String> {
    if !folder.join(SOURCE).is_file() || folder.join("Cargo.toml").exists() {
        drop(writeln!(out, "{{\"sheet\":false}}"));
        return Ok(1);
    }
    let loose = carriers(folder);
    if !loose.is_empty() {
        return Err(format!(
            "{}: a sheet module has no Cargo.toml, Cargo.lock or .rs file, found: {}",
            folder.display(),
            loose.join(", ")
        ));
    }
    let v = version(folder, None)?;
    drop(writeln!(out, "{{\"sheet\":true,\"version\":\"{v}\"}}"));
    Ok(0)
}

/// Whether the CHANGELOG section `## <version>` of the folder has a line `Changed (behaviour):` or `Removed:`.
fn changelog_says(folder: &Path, version: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(folder.join("CHANGELOG.md")) else {
        return false;
    };
    let Some(at) = text.find(&format!("## {version}")) else {
        return false;
    };
    let rest = &text[at + 3..];
    let section = rest.find("\n## ").map_or(rest, |end| &rest[..end]);
    section.contains("Changed (behaviour):") || section.contains("Removed:")
}
