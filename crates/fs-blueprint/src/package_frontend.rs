//! Pattern: Builder (turns one `[[frontend]]` of a checked blueprint into the `RpmSpec` of its own package `fs-frontend-<program>-<id>`; the file format is the adapter's job).
//!
//! Work package N1 (SCHNITT-installer-nachladen §6, decision 8e): the frontend is NOT part of the program package. Its package holds the `AppStream` manifest and the layout (the forms
//! description) below `/usr/share/freesynergy/frontends/<program>/`, `Provides: fs-frontend(<program>) = <version>` (the one search value "who serves this program"), and `Requires:
//! fs-<program> >= <version>`. The program package asks for the recommended one with `Recommends` (`recommended_package`).

use crate::emit::frontend::{frontend_id, manifest_text};
use crate::model::{Blueprint, Frontend};
use crate::package_module::{dir, read_plain};
use crate::package_rpm::{valid_name, LICENSE, REPOSITORY_URL};
use crate::rpm_spec::{Req, RpmSpec, SpecFile};
use std::path::Path;

/// Where the manifests and layouts of the frontends of all programs live on the target system (owned by `freesynergy-filesystem`).
pub const FRONTENDS_DIR: &str = "/usr/share/freesynergy/frontends";
/// The virtual `Provides` of a frontend: `fs-frontend(<program>)`.
#[must_use]
pub fn provides_name(program: &str) -> String {
    format!("fs-frontend({program})")
}

/// The package name of one frontend: `fs-frontend-<program>-<id>`.
#[must_use]
pub fn package_name(bp: &Blueprint, f: &Frontend) -> String {
    format!("fs-frontend-{}-{}", bp.program.name, frontend_id(f))
}

/// The name of the frontend package the program package recommends (`recommended = true`), if one is set.
#[must_use]
pub fn recommended_package(bp: &Blueprint) -> Option<String> {
    bp.frontend
        .iter()
        .find(|f| f.recommended)
        .map(|f| package_name(bp, f))
}

/// The package of one frontend (`folder` holds `scaffold.toml`, the layout file and the licence files).
///
/// # Errors
/// A text when the name is unsafe, a file cannot be read or a licence file is missing.
pub fn frontend_spec(
    bp: &Blueprint,
    f: &Frontend,
    folder: &Path,
    release: &str,
) -> Result<RpmSpec, String> {
    let p = &bp.program;
    let id = frontend_id(f);
    if !valid_name(&p.name) || !valid_name(&id) {
        return Err(format!(
            "the program name {:?} or the frontend id {id:?} is not usable as a package name",
            p.name
        ));
    }
    let name = package_name(bp, f);
    let base = format!("{FRONTENDS_DIR}/{}", p.name);
    let file = |dest: String, bytes: Vec<u8>| SpecFile {
        dest,
        bytes: Some(bytes),
        mode: 0o644,
        config: false,
    };
    let manifest = manifest_text(bp, f).map_err(|e| e.to_string())?;
    let mut files = vec![
        dir(&base),
        file(format!("{base}/{id}.metainfo.xml"), manifest.into_bytes()),
    ];
    // the layout keeps its relative path (`fs:layout` of the manifest names it): `<base>/forms/board.toml`
    let mut at = base.clone();
    if let Some((parent, _)) = f.layout.rsplit_once('/') {
        for part in parent.split('/') {
            at = format!("{at}/{part}");
            files.push(dir(&at));
        }
    }
    files.push(file(
        format!("{base}/{}", f.layout),
        read_plain(&folder.join(&f.layout))?,
    ));
    let lic = format!("/usr/share/licenses/{name}");
    files.push(dir(&lic));
    for l in ["LICENSE-MIT", "LICENSE-APACHE"] {
        files.push(file(format!("{lic}/{l}"), read_plain(&folder.join(l))?));
    }
    let text = |t: &Option<String>| {
        t.as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    Ok(RpmSpec {
        name,
        arch: "noarch".into(),
        version: p.version.clone(),
        release: release.into(),
        license: LICENSE.into(),
        summary: format!("{} (frontend {id})", text(&p.summary.en)),
        description: format!(
            "The frontend {id} of fs-{}: its manifest and its forms description (data, no code).",
            p.name
        ),
        url: Some(REPOSITORY_URL.into()),
        files,
        links: Vec::new(),
        requires: vec![
            Req {
                name: format!("fs-{}", p.name),
                at_least: Some(p.version.clone()),
                ..Req::default()
            },
            Req {
                name: crate::package_module::FILESYSTEM.into(),
                ..Req::default()
            },
        ],
        provides: vec![(provides_name(&p.name), p.version.clone())],
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date: None,
    })
}
