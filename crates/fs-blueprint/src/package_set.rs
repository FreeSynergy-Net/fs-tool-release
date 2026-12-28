//! Pattern: Strategy (every kind of resource set - style, icon set, sound set - is one object behind [`SetKind`], found in [`KINDS`]; a new kind is a new object).
//!
//! `package set KIND FOLDER`: one noarch RPM of ONE set folder (data only), installed at the place the readers of that kind look
//! (`<root>/<folder name>/`). `package msi set` makes the MSI of the same file list (a set is a kind of data package: `Art::Set`, the file list is the RPM's, only the place is mapped, see `SetKind::windows_root`). The set keeps the name of its folder; links are refused; the licence files are named by the caller
//! (a set repository keeps them at its root). The folder it is called in is the checkout: no path leaves it.

use crate::package_module::{dir, read_plain, FILESYSTEM};
use crate::package_msi::Staged;
use crate::package_rpm::{tree, valid_name, REPOSITORY_URL};
use crate::rpm_spec::{Req, RpmSpec, SpecFile};
use std::path::{Component, Path, PathBuf};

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
    /// Whether a set folder of this name may be packaged: the install folder is `<root>/<name>`, so a kind whose root is shared with other `FreeSynergy` folders accepts only its own name.
    fn accepts(&self, set: &str) -> bool {
        let _ = set;
        true
    }
    /// The folder of the readers below the anchor `C:\Program Files\FreeSynergy\` on Windows (forward slashes, empty = the anchor itself): the RPM root without `/usr/share/` and without its leading `freesynergy/` word, so the layout follows the RPM one and cannot drift (`themes/styles`, `sounds`, empty for the flow files).
    fn windows_root(&self) -> String {
        let root = self.root();
        let below = root.strip_prefix("/usr/share/").unwrap_or(root);
        let below = below.strip_prefix("freesynergy").unwrap_or(below);
        below.trim_matches('/').to_string()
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
struct Flows;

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

impl SetKind for Flows {
    fn word(&self) -> &'static str {
        "workflows"
    }
    // the folder the service of the workflow module reads by default (data/default-sources.txt of fs-module-workflow); the flow files lie directly in it
    fn root(&self) -> &'static str {
        "/usr/share/freesynergy"
    }
    // the root is the shared /usr/share/freesynergy: any other folder name would put flow files into another FreeSynergy folder (programs, modules ...)
    fn accepts(&self, set: &str) -> bool {
        set == "workflows"
    }
    fn package(&self, _set: &str) -> String {
        "fs-workflow-flows".into()
    }
    fn main_file(&self, _set: &str) -> String {
        "workflow-aliases.tsv".into()
    }
}

/// Every kind there is.
pub const KINDS: [&dyn SetKind; 4] = [&Styles, &Icons, &Sounds, &Flows];

/// What the package of a set is made of.
pub struct SetInput<'a> {
    /// The checkout: `folder` and `license_files` are relative to it and never leave it.
    pub root: &'a Path,
    pub folder: &'a Path,
    pub version: &'a str,
    pub release: &'a str,
    /// SPDX expression of the files.
    pub license: &'a str,
    pub license_files: &'a [PathBuf],
    /// Other packages this set needs (an icon set that inherits another one).
    pub requires: &'a [String],
}

/// `path` of a set line as a place inside the checkout `root`: relative, no `..`, no link in any component, and its canonical
/// form is still below the canonical root (else a file of the build machine would end up in a signed package).
fn inside(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let said = |why: &str| format!("{}: {why}", path.display());
    let io = |e: std::io::Error| said(&e.to_string());
    let root = root.canonicalize().map_err(io)?;
    let mut at = root.clone();
    for part in path.components() {
        match part {
            Component::CurDir => continue,
            Component::Normal(name) => at.push(name),
            _ => {
                return Err(said(
                    "only a relative path inside the checkout, without `..`",
                ))
            }
        }
        if at.symlink_metadata().map_err(io)?.file_type().is_symlink() {
            return Err(said("a link is not packaged"));
        }
    }
    if !at.canonicalize().map_err(io)?.starts_with(&root) {
        return Err(said("outside the checkout"));
    }
    Ok(at)
}

/// The package of one set.
///
/// # Errors
/// An unusable name, a path that leaves the checkout, a missing main or licence file, a link or an unreadable file.
pub fn set_spec(kind: &dyn SetKind, input: &SetInput) -> Result<RpmSpec, String> {
    let set = input
        .folder
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| valid_name(n))
        .ok_or_else(|| format!("{}: not a usable set name", input.folder.display()))?;
    if !kind.accepts(set) {
        return Err(format!(
            "{}: a {} set folder must be named exactly as it installs below {}",
            input.folder.display(),
            kind.word(),
            kind.root()
        ));
    }
    let main = kind.main_file(set);
    let folder = inside(input.root, input.folder)?;
    read_plain(&folder.join(&main))?;
    if input.license_files.is_empty() {
        return Err("a set package needs at least one --license-file".into());
    }
    let name = kind.package(set);
    let mut files = Vec::new();
    let data = format!("{}/{set}", kind.root());
    files.push(dir(&data));
    tree(&folder, &data, &mut files)?;
    let licenses = format!("/usr/share/licenses/{name}");
    files.push(dir(&licenses));
    for path in input.license_files {
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("{}: no file name", path.display()))?;
        files.push(SpecFile {
            dest: format!("{licenses}/{file}"),
            bytes: Some(read_plain(&inside(input.root, path)?)?),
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

/// The files of the MSI of one set (`set` = its folder name): the files of the RPM below the anchor, the same bytes; the licence files in `licenses/<package>/` (as the frontend MSI does). Requirements of the RPM have no meaning in an MSI.
///
/// # Errors
/// A text when a file of the RPM has no place on Windows.
pub fn set_staged(kind: &dyn SetKind, set: &str, spec: &RpmSpec) -> Result<Vec<Staged>, String> {
    let data = format!("{}/{set}/", kind.root());
    let below = kind.windows_root();
    let lead = if below.is_empty() {
        String::new()
    } else {
        format!("{below}/")
    };
    let mut out = Vec::new();
    for f in &spec.files {
        let Some(bytes) = &f.bytes else { continue };
        let rel = if let Some(rest) = f.dest.strip_prefix(&data) {
            format!("{lead}{set}/{rest}")
        } else if let Some(rest) = f.dest.strip_prefix("/usr/share/licenses/") {
            format!("licenses/{rest}")
        } else {
            return Err(format!("no Windows place for {}", f.dest));
        };
        out.push(Staged {
            rel,
            bytes: bytes.clone(),
        });
    }
    Ok(out)
}
