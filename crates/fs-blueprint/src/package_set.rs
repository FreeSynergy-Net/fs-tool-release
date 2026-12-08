//! Pattern: Strategy (every kind of resource set - style, icon set, sound set - is one object behind [`SetKind`], found in [`KINDS`]; a new kind is a new object).
//!
//! `package set KIND FOLDER`: one noarch RPM of ONE set folder (data only), installed at the place the readers of that kind look
//! (`<root>/<folder name>/`). The set keeps the name of its folder; links are refused; the licence files are named by the caller
//! (a set repository keeps them at its root).

use crate::package_module::{check_plain_dir, dir, read_plain, FILESYSTEM};
use crate::package_rpm::{valid_name, REPOSITORY_URL};
use crate::rpm_spec::{Req, RpmSpec, SpecFile};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What differs between the kinds of sets.
pub trait SetKind: Sync {
    /// The word of the command line.
    fn word(&self) -> &'static str;
    /// The folder the readers of this kind search (each set is a folder in it).
    fn root(&self) -> &'static str;
    /// The package of the set folder `set` (`fs-<word>-<set>`, a leading `fs-` of the set is not said twice).
    fn package(&self, set: &str) -> String {
        format!(
            "fs-{}-{}",
            self.word(),
            set.strip_prefix("fs-").unwrap_or(set)
        )
    }
    /// The file a set of this kind cannot be without.
    fn main_file(&self, set: &str) -> String {
        let _ = set;
        "index.theme".into()
    }
}

struct Styles;
struct Icons;
struct Sounds;

impl SetKind for Styles {
    fn word(&self) -> &'static str {
        "theme"
    }
    fn root(&self) -> &'static str {
        "/usr/share/freesynergy/themes/styles"
    }
    fn main_file(&self, set: &str) -> String {
        format!("{set}.css")
    }
}

impl SetKind for Icons {
    fn word(&self) -> &'static str {
        "icons"
    }
    fn root(&self) -> &'static str {
        "/usr/share/freesynergy/themes/icons"
    }
}

impl SetKind for Sounds {
    fn word(&self) -> &'static str {
        "sounds"
    }
    // the folder of the freedesktop sound theme specification
    fn root(&self) -> &'static str {
        "/usr/share/sounds"
    }
}

/// Every kind there is.
pub const KINDS: [&dyn SetKind; 3] = [&Styles, &Icons, &Sounds];

/// What the package of a set is made of.
pub struct SetInput<'a> {
    pub folder: &'a Path,
    pub version: &'a str,
    pub release: &'a str,
    /// SPDX expression of the files.
    pub license: &'a str,
    pub license_files: &'a [PathBuf],
    /// Other packages this set needs (an icon set that inherits another one).
    pub requires: &'a [String],
}

fn tree(from: &Path, to: &str, files: &mut Vec<SpecFile>) -> Result<(), String> {
    check_plain_dir(from)?;
    files.push(dir(to));
    let mut entries: Vec<PathBuf> = std::fs::read_dir(from)
        .and_then(|d| d.map(|e| e.map(|e| e.path())).collect())
        .map_err(|e| format!("{}: {e}", from.display()))?;
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("{}: the name is not text", path.display()))?;
        let dest = format!("{to}/{name}");
        if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            tree(&path, &dest, files)?;
        } else {
            files.push(SpecFile {
                dest,
                bytes: Some(read_plain(&path)?),
                mode: 0o644,
                config: false,
            });
        }
    }
    Ok(())
}

/// The package of one set.
///
/// # Errors
/// An unusable name, a missing main or licence file, a link or an unreadable file.
pub fn set_spec(kind: &dyn SetKind, input: &SetInput) -> Result<RpmSpec, String> {
    let set = input
        .folder
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| valid_name(n))
        .ok_or_else(|| format!("{}: not a usable set name", input.folder.display()))?;
    let main = kind.main_file(set);
    read_plain(&input.folder.join(&main))?;
    if input.license_files.is_empty() {
        return Err("a set package needs at least one --license-file".into());
    }
    let name = kind.package(set);
    let mut files = Vec::new();
    tree(input.folder, &format!("{}/{set}", kind.root()), &mut files)?;
    let licenses = format!("/usr/share/licenses/{name}");
    files.push(dir(&licenses));
    for path in input.license_files {
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("{}: no file name", path.display()))?;
        files.push(SpecFile {
            dest: format!("{licenses}/{file}"),
            bytes: Some(read_plain(path)?),
            mode: 0o644,
            config: false,
        });
    }
    let needs = |n: &str| Req {
        name: n.into(),
        ..Req::default()
    };
    let mut requires = vec![needs(FILESYSTEM)];
    requires.extend(input.requires.iter().map(|r| needs(r)));
    Ok(RpmSpec {
        name,
        arch: "noarch".into(),
        version: input.version.into(),
        release: input.release.into(),
        license: input.license.into(),
        summary: format!("FreeSynergy {} set {set}", kind.word()),
        description: format!("The {} set {set} (data, no code).", kind.word()),
        url: Some(REPOSITORY_URL.into()),
        files,
        links: Vec::new(),
        requires,
        provides: Vec::new(),
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date: None,
    })
}

const USAGE: &str = "package set (theme|icons|sounds) FOLDER --pkg-version V --license SPDX --license-file FILE... [--requires PKG]... [--rpm-release N] [--source-date SECS] [--out DIR]";

/// `package set ...` (the words AFTER `set`).
///
/// # Errors
/// Wrong words or a package that cannot be made.
pub(crate) fn run(words: &[String], out: &mut dyn Write) -> Result<i32, String> {
    let (x, rest) = crate::cli_package_words::split(words)?;
    let (mut positional, mut license, mut files, mut requires) =
        (Vec::new(), None, Vec::new(), Vec::new());
    let mut to = PathBuf::from(".");
    let mut it = rest.into_iter();
    while let Some(word) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{word} needs a value"));
        match word.as_str() {
            "--license" => license = Some(value()?),
            "--license-file" => files.push(PathBuf::from(value()?)),
            "--requires" => requires.push(value()?),
            "--out" => to = PathBuf::from(value()?),
            w if w.starts_with('-') => return Err(format!("unknown word {w}: {USAGE}")),
            _ => positional.push(word.clone()),
        }
    }
    let [word, folder] = positional.as_slice() else {
        return Err(USAGE.into());
    };
    let kind = KINDS
        .iter()
        .find(|k| k.word() == word)
        .ok_or_else(|| format!("unknown set kind {word}: {USAGE}"))?;
    let mut spec = set_spec(
        *kind,
        &SetInput {
            folder: Path::new(folder),
            version: x.version.as_deref().ok_or(USAGE)?,
            release: &x.release,
            license: license.as_deref().ok_or(USAGE)?,
            license_files: &files,
            requires: &requires,
        },
    )?;
    spec.source_date = x.source_date;
    let path = spec.write_into(&to)?;
    drop(writeln!(
        out,
        "fs-blueprint: made {} (not signed: signing is the CI)",
        path.display()
    ));
    Ok(0)
}
