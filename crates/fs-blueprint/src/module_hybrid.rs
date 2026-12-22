//! Pattern: Facade (module data mode, HYBRID repo: a module with natives; the sheet lives in `sheet/`, Cargo crates stand beside it, one tag for the repo).

use crate::module_sheet::{carriers, check, is_sheet, listed_by_git, version, COPY, SOURCE};
use fs_types::describe::PublishedKinds;
use std::path::Path;

/// The folder of the sheet of a HYBRID module repo (a module with natives: the sheet in `sheet/`, Cargo crates beside it, one tag for the repo): `<repo>/sheet` when it is a sheet module
/// (root `commands.toml` + `metainfo.xml` + no Cargo file inside) and the repo has a root `Cargo.toml` and no root `commands.toml`. `None` for a pure sheet module or anything else.
#[must_use]
pub fn hybrid_folder(repo: &Path) -> Option<std::path::PathBuf> {
    let sheet = repo.join("sheet");
    (repo.join("Cargo.toml").is_file() && !repo.join(SOURCE).exists() && is_sheet(&sheet))
        .then_some(sheet)
}

/// The message when a repo that looks hybrid (root `Cargo.toml`, `sheet/commands.toml`) holds a Cargo file or Rust source inside `sheet/`; `None` otherwise.
#[must_use]
pub fn code_inside_sheet(repo: &Path) -> Option<String> {
    let sheet = repo.join("sheet");
    if !(repo.join("Cargo.toml").is_file() && sheet.join(SOURCE).is_file()) {
        return None;
    }
    let inside = carriers(&sheet);
    (!inside.is_empty()).then(|| {
        format!(
            "Cargo file or Rust source inside sheet/ of a hybrid module (the sheet is pure data; the crates stand beside it): {}",
            inside.join(", ")
        )
    })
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
    let inside = carriers(&sheet);
    if !inside.is_empty() {
        return Err(format!(
            "Cargo file or Rust source inside sheet/ of a hybrid module (the sheet is pure data; the crates stand beside it): {}",
            inside.join(", ")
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
