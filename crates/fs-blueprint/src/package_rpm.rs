//! Pattern: Builder (turns a checked blueprint folder, or the definition of `freesynergy-release`, into an `RpmSpec` (`replaces` of the manifest becomes `Obsoletes`, Adapter manifest to rpm relation); the file format is the adapter's job).
//!
//! ADR 0094 table (b): a program is a noarch package `fs-<name>` with its data below `/usr/share/freesynergy/programs/<name>/`, a `.desktop` entry
//! (`Exec=fs-<name>`), the command `/usr/bin/fs-<name>` (a link to `fs-starter`), and `Requires` taken from the blueprint (`fs-starter`, `freesynergy-filesystem`, and `fs-module-<x> >= version` per `[[module]]` of kind standard or toolkit, `Recommends` instead when the row says `recommended = true`; a component needs no package) and the two licence files below `/usr/share/licenses/fs-<name>/`.

use crate::emit::slot::pascal;
use crate::kit::Kind;
use crate::model::Blueprint;
use crate::package_module::{check_plain_dir, dir, read_plain, FORM_SOURCE};
use crate::package_road::{ProgramRoad, StarterRoad};
use crate::rpm_spec::{Obsolete, RpmSpec, SpecFile};
use std::path::{Path, PathBuf};

pub use crate::package_module::{
    filesystem_spec, module_package, module_spec, module_spec_with, ModuleInput, FILESYSTEM,
    MODULES_LIBEXEC, MODULES_SHARE,
};
pub use crate::release_args::{check_fingerprint, checked_key, checked_pages_url};

/// Where the data of programs lives on the target system.
pub const PROGRAMS_DIR: &str = "/usr/share/freesynergy/programs";
/// The default licence of the project (`workspace.package.license`).
pub const LICENSE: &str = "MIT OR Apache-2.0";
/// The address of the data repo that serves the dnf source (decision 2026-11-23: FreeSynergy-Net/Repository).
pub const REPOSITORY_URL: &str = "https://github.com/FreeSynergy-Net/Repository";
/// The Pages address of that repo. NOT KNOWN YET (Pages is switched on in order 4): a placeholder, `release_spec` refuses to build with it.
pub const PAGES_URL: &str = "PAGES-URL-NOT-SET";
/// The place of the public key on the target system.
pub const KEY_PATH: &str = "/etc/pki/rpm-gpg/RPM-GPG-KEY-freesynergy";
/// The place of the dnf source on the target system.
pub const REPO_FILE: &str = "/etc/yum.repos.d/freesynergy.repo";

/// The first `fs-starter` that takes the name it was called by for the program (v0.0.14; v0.0.13 ignores it). The command of the package and its `.desktop` entry need it, so `Requires` never goes below it.
pub(crate) const STARTER_WITH_COMMAND: &str = "0.0.14";

/// The numbers of a version `x.y.z` (compared part by part, never as text: 0.0.10 > 0.0.9); `None` when it is no such version.
pub(crate) fn version_nums(v: &str) -> Option<Vec<u64>> {
    v.split('.').map(|p| p.parse().ok()).collect()
}

/// A program name that is safe as a file name and as a package name.
pub(crate) fn valid_name(n: &str) -> bool {
    n.split('-').all(|p| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

/// The ONE walker of a folder into the files of a package (`to` itself is the caller's row): plain files and folders only, sorted by name. A link
/// (the folder `from` too), anything that is no plain file and a name that is not UTF-8 are refused.
pub(crate) fn tree(from: &Path, to: &str, out: &mut Vec<SpecFile>) -> Result<(), String> {
    check_plain_dir(from)?;
    let mut list: Vec<PathBuf> = std::fs::read_dir(from)
        .and_then(|d| d.map(|e| e.map(|e| e.path())).collect())
        .map_err(|e| format!("{}: {e}", from.display()))?;
    list.sort();
    for path in list {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("{}: the name is not text", path.display()))?;
        let dest = format!("{to}/{name}");
        if path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            out.push(dir(&dest));
            tree(&path, &dest, out)?;
        } else {
            out.push(SpecFile {
                dest,
                bytes: Some(read_plain(&path)?),
                mode: 0o644,
                config: false,
            });
        }
    }
    Ok(())
}

/// The licence files a program carries (as the module package does, `/usr/share/licenses/<package>/`).
const LICENSE_FILES: [&str; 2] = ["LICENSE-MIT", "LICENSE-APACHE"];

/// Rule (Pattern: Specification, one predicate): only a module of kind `standard` or `toolkit` is a package of its own and a `Requires`; a `component` is display-only data of the host and fs-starter (no package `fs-module-<component>` exists).
#[must_use]
pub fn needs_package(kind: &str) -> bool {
    matches!(Kind::parse(kind), Some(Kind::Standard | Kind::Toolkit))
}

/// The package `fs-<name>` of a blueprint folder (`scaffold.toml`, `forms/`, `LICENSE-MIT`, `LICENSE-APACHE`). The lowest `fs-starter` version is the highest of [`STARTER_WITH_COMMAND`], `[program] starter_min` and `starter_min` (the option), which can only raise it.
///
/// # Errors
/// A text when the name is unsafe, a file cannot be read, a licence file is missing or a link is in the folder.
pub fn program_spec(
    bp: &Blueprint,
    folder: &Path,
    starter_min: Option<&str>,
    release: &str,
) -> Result<RpmSpec, String> {
    program_package(bp, folder, &StarterRoad { starter_min }, release)
}

/// The skeleton of every package that carries the description files of a program; what differs per road is a hook of [`ProgramRoad`].
pub(crate) fn program_package(
    bp: &Blueprint,
    folder: &Path,
    road: &dyn ProgramRoad,
    release: &str,
) -> Result<RpmSpec, String> {
    let p = &bp.program;
    if !valid_name(&p.name) {
        return Err(format!(
            "the program name {:?} is not usable as a package name",
            p.name
        ));
    }
    let base = format!("{PROGRAMS_DIR}/{}", p.name);
    let file = |dest: String, bytes: Vec<u8>, mode| SpecFile {
        dest,
        bytes: Some(bytes),
        mode,
        config: false,
    };
    let scaffold = std::fs::read(folder.join("scaffold.toml")).map_err(|e| e.to_string())?;
    let mut files = vec![
        SpecFile {
            dest: base.clone(),
            bytes: None,
            mode: 0o755,
            config: false,
        },
        file(format!("{base}/scaffold.toml"), scaffold, 0o644),
    ];
    if folder.join("forms").is_dir() {
        files.push(SpecFile {
            dest: format!("{base}/forms"),
            bytes: None,
            mode: 0o755,
            config: false,
        });
        tree(&folder.join("forms"), &format!("{base}/forms"), &mut files)?;
        // N3 (card in FEATURES-OPEN): once the starter looks into the frontend package, `[[frontend]]` layouts leave this package (files.retain). Until then the layout is in BOTH packages (paths differ: programs/<p>/forms/.. and frontends/<p>/forms/.., no conflict).
    }
    // the generated install layout (format 3) travels in the package at the SAME relative path as in the repo: the installer and the starter read it from the installed program, never from the repo
    // (a link at `packaging` or at `layout` is refused: nothing a link points at is packaged)
    let packaging = folder.join("packaging");
    if packaging.symlink_metadata().is_ok() {
        check_plain_dir(&packaging)?;
        let layout = packaging.join("layout");
        if layout.symlink_metadata().is_ok() {
            files.push(dir(&format!("{base}/packaging")));
            files.push(dir(&format!("{base}/packaging/layout")));
            tree(&layout, &format!("{base}/packaging/layout"), &mut files)?;
        }
    }
    // the declaration of the settings (Pflicht, an empty list is valid) and the words of the program: the same relative paths as in a module package
    let settings =
        crate::package_settings::checked(folder, crate::package_settings::Art::Program, &p.name)?;
    files.push(dir(&format!("{base}/catalog")));
    // the place of the file is asked of fs-settings (`CatalogPlace`), not kept in a second table here
    let owner = fs_settings::Owner::new(fs_settings::OwnerKind::Program, &p.name)
        .map_err(|_| format!("the program name {:?} is no owner name", p.name))?;
    let dest = fs_settings::CatalogPlace::of(fs_settings::OwnerKind::Program)
        .installed(&owner)
        .ok_or("no install place for a program")?;
    files.push(file(dest, settings, 0o644));
    crate::package_texts::pack_texts(folder, &base, &mut files)?;
    let lic = format!("/usr/share/licenses/fs-{}", p.name);
    files.push(dir(&lic));
    for l in LICENSE_FILES {
        files.push(file(
            format!("{lic}/{l}"),
            read_plain(&folder.join(l))?,
            0o644,
        ));
    }
    let app = format!(
        "/usr/share/applications/net.freesynergy.{}.desktop",
        pascal(&p.name)
    );
    let entry = crate::emit::files::desktop_entry(bp).map_err(|e| e.to_string())?;
    files.push(file(app, entry.into_bytes(), 0o644));
    files.extend(road.files(&p.name));
    let requires = road.requires(bp)?;
    let text = |t: &Option<String>| {
        t.as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    Ok(RpmSpec {
        name: road.package(&p.name),
        arch: road.arch().into(),
        version: p.version.clone(),
        release: release.into(),
        license: LICENSE.into(),
        summary: text(&p.summary.en),
        description: text(&p.description.en),
        url: Some(REPOSITORY_URL.into()),
        files,
        links: road.links(&p.name)?,
        requires,
        provides: match bp.contract.form_source_level {
            None => Vec::new(),
            Some(0) => return Err("contract.form_source_level must be a whole number >= 1".into()),
            Some(l) => vec![(FORM_SOURCE.into(), l.to_string())],
        },
        obsoletes: obsoletes(p),
        conflicts: road.conflicts(&p.name),
        source_date: None,
    })
}

/// `replaces` of the manifest as the relation of the package (the RPM writes `Obsoletes`, the MSI the Upgrade table).
fn obsoletes(p: &crate::model::Program) -> Vec<Obsolete> {
    p.replaces
        .iter()
        .map(|r| Obsolete {
            name: r.id.clone(),
            below: r.below.clone(),
            kind: r.kind.clone(),
        })
        .collect()
}

/// The dnf source: ONE section `[freesynergy]`, on (decision 9f, 2026-11-23: one channel, it holds pre-releases too; no nightly section, no `enabled=0`). Packages and the repo data are checked (`gpgcheck`, `repo_gpgcheck`).
#[must_use]
pub fn repo_file(pages: &str) -> String {
    format!(
        "[freesynergy]\nname=FreeSynergy\nbaseurl={pages}/rpm/stable\nenabled=1\ngpgcheck=1\nrepo_gpgcheck=1\ngpgkey=file://{KEY_PATH}\n"
    )
}

/// The package `freesynergy-release`: the dnf source and the PUBLIC key. Its version follows the fs-blueprint version; when the key or the URL changes, `--pkg-version` MUST be raised (else dnf sees no update).
///
/// # Errors
/// A text when `pages` is refused (see `checked_pages_url`), or `key` is not an armored public key with the expected fingerprint (a secret key must never end up in a package).
pub fn release_spec(
    pages: &str,
    key: &[u8],
    fingerprint: &str,
    version: &str,
    release: &str,
) -> Result<RpmSpec, String> {
    let pages = checked_pages_url(pages)?;
    let pages = pages.as_str();
    let key = checked_key(key, fingerprint)?;
    let cfg = |dest: &str, bytes: Vec<u8>| SpecFile {
        dest: dest.into(),
        bytes: Some(bytes),
        mode: 0o644,
        config: true,
    };
    Ok(RpmSpec {
        name: "freesynergy-release".into(),
        arch: "noarch".into(),
        version: version.into(),
        release: release.into(),
        license: LICENSE.into(),
        summary: "FreeSynergy package source and signing key".into(),
        description: "The package source of FreeSynergy (one channel; it holds pre-releases too).\nAnd the public key that signs the packages and the repo data.".into(),
        url: Some(REPOSITORY_URL.into()),
        files: vec![
            cfg(REPO_FILE, repo_file(pages).into_bytes()),
            SpecFile { dest: KEY_PATH.into(), bytes: Some(key), mode: 0o644, config: false },
        ],
        links: Vec::new(),
        requires: Vec::new(),
        provides: Vec::new(),
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date: None,
    })
}
