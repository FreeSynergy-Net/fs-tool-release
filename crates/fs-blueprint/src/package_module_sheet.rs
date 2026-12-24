//! Pattern: Builder (the package of a sheet module, module data mode: the same layout as `package_module`, but noarch, no `service`, and `catalog/commands.json` generated from `commands.toml` at package time).

use crate::package_module::{
    check_plain_dir, dir, module_package, read_plain, requires_of, MODULES_LIBEXEC, MODULES_SHARE,
};
use crate::package_rpm::{tree, LICENSE, REPOSITORY_URL};
use crate::rpm_spec::{RpmSpec, SpecFile};
use fs_types::describe::PublishedKinds;
use sha2::{Digest, Sha256};
use std::path::Path;

/// What `module_sheet_spec` needs besides the folder: the version is the folder's (`module_sheet::version`).
pub struct SheetInput<'a> {
    /// Host module name (`movie`).
    pub name: &'a str,
    pub version: &'a str,
    pub release: &'a str,
    /// A HYBRID repo (sheet in `sheet/`, Cargo crates beside it): the built service and the repo root (the licences stand there). `None` for a pure sheet module.
    pub hybrid: Option<HybridInput<'a>>,
}

/// The natives of a hybrid module package: the built service (`service`, 0755, when there is one), its CPU and the repo root.
pub struct HybridInput<'a> {
    /// The built service; `None` = natives are a library only (no service in the package, noarch).
    pub binary: Option<&'a Path>,
    pub arch: &'a str,
    pub repo: &'a Path,
}

/// The `service` file of a hybrid package with a built service; none for a pure sheet module and for natives that are only a library.
fn service_file(hybrid: Option<&HybridInput<'_>>, base: &str) -> Result<Option<SpecFile>, String> {
    let Some((h, binary)) = hybrid.and_then(|h| h.binary.map(|b| (h, b))) else {
        return Ok(None);
    };
    crate::package_module::check_arch(h.arch)?;
    Ok(Some(SpecFile {
        dest: format!("{base}/service"),
        bytes: Some(crate::package_module::read(binary)?),
        mode: 0o755,
        config: false,
    }))
}

/// The package spec of a HYBRID repo (the sheet in `sheet/`, Cargo crates beside it): the generated catalog and, when `--binary` is given, the built service; without
/// `--binary` the natives are a library that only the CI checks and the package is the sheet alone, noarch, like a pure sheet module.
///
/// # Errors
/// The text of a refusal of the sheet, the arch or an unreadable file.
pub(crate) fn hybrid_module_spec(
    sheet: &Path,
    repo: &Path,
    x: &crate::cli_package_words::Extra,
    (name, version): (&str, &str),
) -> Result<RpmSpec, String> {
    let published = x.parents.published(sheet)?;
    let arch = x.arch.as_deref().unwrap_or(std::env::consts::ARCH);
    let hybrid = Some(HybridInput {
        binary: x.binary.as_deref(),
        arch,
        repo,
    });
    let input = SheetInput {
        name,
        version,
        release: &x.release,
        hybrid,
    };
    module_sheet_spec(sheet, &input, &published)
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |s, b| s + &format!("{b:02x}"))
}

/// The package `fs-module-<name>` of a sheet module folder: `catalog/` (forms, settings; a committed `commands.json` is refused), the generated `catalog/commands.json`,
/// `data/`, `samples.toml` and `samples/` (the sample set the host serves) and `texts/` when present, `provenance.toml` (generator version and sha256 of `commands.toml`, so a rebuild from the tag gives the same bytes), `metainfo.xml`, the licences.
///
/// # Errors
/// A text when the name is unusable, a required file is missing, a link is in the folder, or the sheet is refused.
pub fn module_sheet_spec(
    folder: &Path,
    i: &SheetInput<'_>,
    published: &dyn PublishedKinds,
) -> Result<RpmSpec, String> {
    let pkg = module_package(i.name)?;
    if !crate::module_sheet::is_sheet(folder) {
        return Err(format!(
            "{}: not a sheet module (a root commands.toml and no Cargo.toml)",
            folder.display()
        ));
    }
    crate::module_sheet::check(folder, Some(i.version), published)?;
    let json = crate::module_sheet::generate(folder, i.version, published)?;
    let source = read_plain(&folder.join("commands.toml"))?;
    let base = format!("{MODULES_LIBEXEC}/{}", i.name);
    let lic = format!("/usr/share/licenses/{pkg}");
    let file = |dest: String, bytes: Vec<u8>| SpecFile {
        dest,
        bytes: Some(bytes),
        mode: 0o644,
        config: false,
    };
    let doc: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let mut files = vec![dir(&base)];
    files.extend(service_file(i.hybrid.as_ref(), &base)?);
    files.push(dir(&format!("{base}/catalog")));
    check_plain_dir(&folder.join("catalog"))?;
    crate::package_settings::checked(folder, crate::package_settings::Art::Module, i.name)?;
    tree(
        &folder.join("catalog"),
        &format!("{base}/catalog"),
        &mut files,
    )?;
    files.push(file(
        format!("{base}/catalog/commands.json"),
        json.clone().into_bytes(),
    ));
    if folder.join("data").is_dir() {
        files.push(dir(&format!("{base}/data")));
        tree(&folder.join("data"), &format!("{base}/data"), &mut files)?;
    }
    // the sample set of the module (PLAN-host-sample-set): `samples.toml` at the package root and its bytes in `samples/`, read by the host at start
    if folder.join("samples.toml").exists() {
        files.push(file(
            format!("{base}/samples.toml"),
            read_plain(&folder.join("samples.toml"))?,
        ));
    }
    if folder.join("samples").is_dir() {
        files.push(dir(&format!("{base}/samples")));
        tree(
            &folder.join("samples"),
            &format!("{base}/samples"),
            &mut files,
        )?;
    }
    crate::package_texts::pack_texts(folder, &base, &mut files)?;
    crate::package_flows::pack_workflows(folder, i.name, &mut files)?;
    let prov = format!(
        "generator = \"fs-blueprint {}\"\ncommands_toml_sha256 = \"{}\"\ncommands_json_sha256 = \"{}\"\n",
        env!("CARGO_PKG_VERSION"),
        hex(&source),
        hex(json.as_bytes())
    );
    files.push(file(format!("{base}/provenance.toml"), prov.into_bytes()));
    files.push(file(
        format!("{MODULES_SHARE}/{}.metainfo.xml", i.name),
        read_plain(&folder.join("metainfo.xml"))?,
    ));
    files.push(dir(&lic));
    let licences = i.hybrid.as_ref().map_or(folder, |h| h.repo);
    for l in ["LICENSE-MIT", "LICENSE-APACHE"] {
        files.push(file(format!("{lic}/{l}"), read_plain(&licences.join(l))?));
    }
    Ok(RpmSpec {
        summary: format!("FreeSynergy module {}", i.name),
        description: if i.hybrid.as_ref().is_some_and(|h| h.binary.is_some()) {
            format!("The module {} of FreeSynergy: its service and its sheet (kinds, commands and forms) served by the object host.", i.name)
        } else {
            format!("The module {} of FreeSynergy: a sheet (its kinds, commands and forms) served by the object host.", i.name)
        },
        name: pkg,
        arch: i
            .hybrid
            .as_ref()
            .filter(|h| h.binary.is_some())
            .map_or("noarch", |h| h.arch)
            .into(),
        version: i.version.into(),
        release: i.release.into(),
        license: LICENSE.into(),
        url: Some(REPOSITORY_URL.into()),
        files,
        links: Vec::new(),
        requires: requires_of(&doc, &folder.join("commands.toml"), i.name)?,
        provides: Vec::new(),
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date: None,
    })
}
