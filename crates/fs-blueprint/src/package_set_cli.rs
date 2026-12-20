//! Pattern: Facade (the words of `package set` and `package msi set`: both read the same words once, `package set` writes the RPM of `package_set`, `package msi set` the `WiX` source of the same file list).
//!
//! Split from `package_set` (one responsibility: the command line; what a set is lives there).

use crate::package_msi::{self, Art};
use crate::package_set::{set_spec, set_staged, SetInput, SetKind, KINDS};
use crate::rpm_spec::RpmSpec;
use std::io::Write;
use std::path::{Path, PathBuf};

const USAGE: &str = "package set (theme|icons|sounds|workflows) FOLDER --pkg-version V --license SPDX --license-file FILE... [--requires PKG]... [--rpm-release N] [--source-date SECS] [--out DIR]";

/// The words of `package set` and `package msi set`, read once.
struct Words {
    x: crate::cli_package_words::Extra,
    kind: &'static dyn SetKind,
    folder: String,
    license: String,
    files: Vec<PathBuf>,
    requires: Vec<String>,
    out: Option<PathBuf>,
}

fn read(words: &[String]) -> Result<Words, String> {
    let (x, rest) = crate::cli_package_words::split(words)?;
    let (mut positional, mut license, mut files, mut requires) =
        (Vec::new(), None, Vec::new(), Vec::new());
    let mut to = None;
    let mut it = rest.into_iter();
    while let Some(word) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{word} needs a value"));
        match word.as_str() {
            "--license" => license = Some(value()?),
            "--license-file" => files.push(PathBuf::from(value()?)),
            "--requires" => requires.push(value()?),
            "--out" => to = Some(PathBuf::from(value()?)),
            w if w.starts_with('-') => return Err(format!("unknown word {w}: {USAGE}")),
            _ => positional.push(word.clone()),
        }
    }
    let [word, folder] = positional.as_slice() else {
        return Err(USAGE.into());
    };
    let kind = *KINDS
        .iter()
        .find(|k| k.word() == word)
        .ok_or_else(|| format!("unknown set kind {word}: {USAGE}"))?;
    Ok(Words {
        x,
        kind,
        folder: folder.clone(),
        license: license.ok_or(USAGE)?,
        files,
        requires,
        out: to,
    })
}

fn spec_of(w: &Words) -> Result<RpmSpec, String> {
    set_spec(
        w.kind,
        &SetInput {
            root: Path::new("."),
            folder: Path::new(&w.folder),
            version: w.x.version.as_deref().ok_or(USAGE)?,
            release: &w.x.release,
            license: &w.license,
            license_files: &w.files,
            requires: &w.requires,
        },
    )
}

/// `package set ...` (the words AFTER `set`).
///
/// # Errors
/// Wrong words or a package that cannot be made.
pub(crate) fn run(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let w = read(words)?;
    let mut spec = spec_of(&w)?;
    spec.source_date = w.x.source_date;
    let to = w.out.unwrap_or_else(|| PathBuf::from("."));
    let path = w.x.format().write_into(&spec, &to)?;
    drop(writeln!(
        out,
        "fs-blueprint: made {} (not signed: signing is the CI)",
        path.display()
    ));
    Ok(0)
}

/// `package msi set ... --out DIR` (the words AFTER `set`): the `WiX` source and the stage folder of the set in `DIR/<package>/` (the same layout as `package msi frontend`; candle and light make the MSI).
///
/// # Errors
/// Wrong words, a set that cannot be made or files that cannot be written.
pub(crate) fn run_msi(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let w = read(words)?;
    let spec = spec_of(&w)?;
    let dir = w.out.as_ref().ok_or("package msi set needs --out DIR")?;
    let set = Path::new(&w.folder)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let files = set_staged(w.kind, set, &spec)?;
    let product = w.x.product.clone().unwrap_or_else(|| spec.summary.clone());
    let wxs = package_msi::render(
        Art::Set,
        &spec.name,
        &spec.name,
        &product,
        &package_msi::stage_entries(&files),
        &[],
    );
    let sub = dir.join(&spec.name);
    package_msi::write(&sub, &wxs, &files)?;
    drop(writeln!(
        out,
        "fs-blueprint: made {}/main.wxs and {} staged files (UpgradeCode {})",
        sub.display(),
        files.len(),
        package_msi::upgrade_code(Art::Set, &spec.name)
    ));
    Ok(0)
}
