//! Pattern: Builder (the dependencies of a module are read from its `commands.json` as plain data, Adapter to the RPM tags; turns a module folder, or the definition of `freesynergy-filesystem`, into an `RpmSpec`; the file format is the adapter's job).
//!
//! ENTSCHEID-install §1: a module is an arch package `fs-module-<name>` with its service below `/usr/libexec/freesynergy/modules/<name>/`.

use crate::package_rpm::{tree, valid_name, LICENSE, PROGRAMS_DIR, REPOSITORY_URL};
use crate::rpm_spec::{Req, ReqKind, RpmSpec, SpecFile};
use serde::Deserialize;
use std::path::Path;

/// The package that owns the shared folders; every module and program package requires it (INST-4a).
pub const FILESYSTEM: &str = "freesynergy-filesystem";
/// The virtual package a host provides (`= <level>`) and a module requires (`>= <level>`): the level of the form source contract (`FORM_SOURCE_LEVEL` of fs-interfaces; only `>=`, no upper bound).
pub const FORM_SOURCE: &str = "freesynergy-form-source";
/// Where the host looks for modules: one folder per module, `service` inside (INST-2a: one place).
pub const MODULES_LIBEXEC: &str = "/usr/libexec/freesynergy/modules";
/// Where the self-description (`AppStream` metainfo) of a module lives.
pub const MODULES_SHARE: &str = "/usr/share/freesynergy/modules";

/// The package name of a module: `fs-module-<name>`. `name` is the HOST module name (`planning`), never the repo or crate name
/// (`fs-modules-planning` would become `fs-module-modules-planning`; there is no stripping, a name with `fs-` is refused).
///
/// # Errors
/// A text when the name is unsafe or starts with `fs-`.
pub fn module_package(name: &str) -> Result<String, String> {
    if name.starts_with("fs-") {
        return Err(format!(
            "the module name {name:?} starts with fs-: use the name of the host module (planning), not the repo name"
        ));
    }
    if !valid_name(name) {
        return Err(format!(
            "the module name {name:?} is not usable as a package name"
        ));
    }
    Ok(format!("fs-module-{name}"))
}

pub(crate) fn dir(dest: &str) -> SpecFile {
    SpecFile {
        dest: dest.into(),
        bytes: None,
        mode: 0o755,
        config: false,
    }
}

/// The package `freesynergy-filesystem`: it owns the shared folders and has no files (so `rpm -qf` names a owner for each folder, `unowned-dirs.sh` stays empty). Version follows fs-blueprint.
#[must_use]
pub fn filesystem_spec(version: &str, release: &str) -> RpmSpec {
    RpmSpec {
        name: FILESYSTEM.into(),
        arch: "noarch".into(),
        version: version.into(),
        release: release.into(),
        license: LICENSE.into(),
        summary: "FreeSynergy shared folders".into(),
        description: "Owns the folders that modules, programs and frontends of FreeSynergy share."
            .into(),
        url: Some(REPOSITORY_URL.into()),
        links: Vec::new(),
        files: [
            "/usr/libexec/freesynergy",
            MODULES_LIBEXEC,
            "/usr/share/freesynergy",
            PROGRAMS_DIR,
            MODULES_SHARE,
            "/usr/share/freesynergy/frontends",
        ]
        .iter()
        .map(|d| dir(d))
        .collect(),
        requires: Vec::new(),
        provides: Vec::new(),
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date: None,
    }
}

/// The CPUs a module package may be built for.
const ARCHES: [&str; 2] = ["x86_64", "aarch64"];

/// A CPU a package with a binary can be made for.
pub(crate) fn check_arch(arch: &str) -> Result<(), String> {
    if ARCHES.contains(&arch) {
        return Ok(());
    }
    Err(format!(
        "the CPU {arch:?} is not supported (x86_64 | aarch64)"
    ))
}

/// What `module_spec` needs besides the folder.
pub struct ModuleInput<'a> {
    /// Host module name (`planning`).
    pub name: &'a str,
    pub version: &'a str,
    pub release: &'a str,
    /// The built `service` binary.
    pub binary: &'a Path,
    /// `x86_64` or `aarch64`.
    pub arch: &'a str,
}

pub(crate) fn read(p: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}

/// A file of the module folder that is a plain file: a link is refused (it could pull a file of the build machine into a signed package).
pub(crate) fn read_plain(p: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{}: a link is not packaged", p.display()));
    }
    if !meta.is_file() {
        return Err(format!("{}: not a plain file", p.display()));
    }
    read(p)
}

/// The folder `catalog` must be a real folder, not a link.
pub(crate) fn check_plain_dir(p: &Path) -> Result<(), String> {
    let meta = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if meta.file_type().is_symlink() {
        return Err(format!("{}: a link is not packaged", p.display()));
    }
    if !meta.is_dir() {
        return Err(format!("{}: not a folder", p.display()));
    }
    Ok(())
}

/// The package `fs-module-<name>` of a module folder (`catalog/commands.json`, `catalog/forms.json`, `catalog/settings.toml` (Pflicht, an empty list is valid),
/// `metainfo.xml`, `LICENSE-MIT`, `LICENSE-APACHE`) and the built binary. Layout and modes: ENTSCHEID-install §1.
/// The binary is `service` 0755 root:root, everything else 0644; the package owns its own folders (`%dir`), the shared ones belong to `freesynergy-filesystem`.
///
/// # Errors
/// A text when the name or CPU is unusable, a required file is missing, or a link is in the folder.
pub fn module_spec(folder: &Path, i: &ModuleInput) -> Result<RpmSpec, String> {
    module_spec_with(folder, i, &fs_types::describe::BaseKinds)
}

/// [`module_spec`] with the kinds published elsewhere (the pinned parents of `commands.toml`, `ParentSource::published`).
///
/// # Errors
/// As [`module_spec`], and the refusals of the sheet rules.
pub fn module_spec_with(
    folder: &Path,
    i: &ModuleInput,
    published: &dyn fs_types::describe::PublishedKinds,
) -> Result<RpmSpec, String> {
    let pkg = module_package(i.name)?;
    check_arch(i.arch)?;
    let base = format!("{MODULES_LIBEXEC}/{}", i.name);
    let lic = format!("/usr/share/licenses/{pkg}");
    let file = |dest: String, bytes, mode| SpecFile {
        dest,
        bytes: Some(bytes),
        mode,
        config: false,
    };
    let mut files = vec![
        dir(&base),
        file(format!("{base}/service"), read(i.binary)?, 0o755),
        dir(&format!("{base}/catalog")),
    ];
    check_plain_dir(&folder.join("catalog"))?;
    for need in ["commands.json", "forms.json"] {
        if !folder.join("catalog").join(need).is_file() {
            return Err(format!("catalog/{need} is missing in {}", folder.display()));
        }
    }
    // with a `commands.toml` the packaged `commands.json` is the generated one (OM-4c-4)
    crate::module_commands::check_with(folder, Some(i.version), published)?;
    // `catalog/settings.toml` is Pflicht (an empty list is valid), `catalog/settings.json` is refused; the file then goes with the rest of the folder
    crate::package_settings::checked(folder, crate::package_settings::Art::Module, i.name)?;
    tree(
        &folder.join("catalog"),
        &format!("{base}/catalog"),
        &mut files,
    )?;
    crate::package_texts::pack_texts(folder, &base, &mut files)?;
    crate::package_flows::pack_workflows(folder, i.name, &mut files)?;
    files.push(file(
        format!("{MODULES_SHARE}/{}.metainfo.xml", i.name),
        read_plain(&folder.join("metainfo.xml"))?,
        0o644,
    ));
    files.push(dir(&lic));
    for l in ["LICENSE-MIT", "LICENSE-APACHE"] {
        files.push(file(
            format!("{lic}/{l}"),
            read_plain(&folder.join(l))?,
            0o644,
        ));
    }
    Ok(RpmSpec {
        summary: format!("FreeSynergy module {}", i.name),
        description: format!(
            "The module {} of FreeSynergy: the service, its commands and forms.",
            i.name
        ),
        name: pkg,
        arch: i.arch.into(),
        version: i.version.into(),
        release: i.release.into(),
        license: LICENSE.into(),
        url: Some(REPOSITORY_URL.into()),
        files,
        links: Vec::new(),
        requires: module_requires(folder, i.name)?,
        provides: Vec::new(),
        obsoletes: Vec::new(),
        conflicts: Vec::new(),
        source_date: None,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NeedRow {
    module: String,
    required: bool,
    /// `x.y.z`: the oldest version of the module that is enough (`Requires: fs-module-<module> >= x.y.z`); missing = any version.
    #[serde(default)]
    at_least: Option<String>,
}

/// The dependencies of a module package: always `freesynergy-filesystem`, plus every entry of `requires` in `catalog/commands.json`
/// (`required: true` = `Requires`, `false` = `Recommends`, package `fs-module-<module>`; optional `at_least` x.y.z gives `>= x.y.z`) and, when `form_source_level` (whole number >= 1) is set, `Requires: freesynergy-form-source >= <level>`.
/// A `host` line (`>= 0.2`, a sheet-only module) gives `Requires: fs-object-host >= 0.2` (see `package_host`).
/// No `requires` field: only the filesystem.
///
/// # Errors
/// A text when `requires` is not a list of `{module, required}`, a module name is not `[a-z0-9-]` (or starts with `fs-`), or a module names itself.
fn module_requires(folder: &Path, own: &str) -> Result<Vec<Req>, String> {
    let file = folder.join("catalog/commands.json");
    let bytes = read_plain(&file)?;
    let doc: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    requires_of(&doc, &file, own)
}

/// [`module_requires`] over the document itself (a sheet module generates it at package time and has no file to read); `file` only names the source in messages.
pub(crate) fn requires_of(
    doc: &serde_json::Value,
    file: &Path,
    own: &str,
) -> Result<Vec<Req>, String> {
    let at = |m: String| format!("{}: requires: {m}", file.display());
    let mut out = vec![Req {
        name: FILESYSTEM.into(),
        ..Req::default()
    }];
    if let Some(l) = doc.get("form_source_level") {
        let level = l.as_u64().filter(|n| *n >= 1).ok_or_else(|| {
            format!(
                "{}: form_source_level must be a whole number >= 1, found {l}",
                file.display()
            )
        })?;
        out.push(Req {
            name: FORM_SOURCE.into(),
            at_least: Some(level.to_string()),
            ..Req::default()
        });
    }
    if let Some(line) = doc.get("host") {
        out.push(crate::package_host::host_requirement(file, line)?);
    }
    let Some(raw) = doc.get("requires").cloned() else {
        return Ok(out);
    };
    let rows: Vec<NeedRow> = serde_json::from_value(raw).map_err(|e| at(e.to_string()))?;
    for r in rows {
        if r.module == own {
            return Err(at(format!("the module {own:?} requires itself")));
        }
        if let Some(v) = &r.at_least {
            if !crate::form::is_semver(v) {
                return Err(at(format!("at_least {v:?} of {:?} is not x.y.z", r.module)));
            }
        }
        let name = module_package(&r.module).map_err(at)?;
        let kind = if r.required {
            ReqKind::Requires
        } else {
            ReqKind::Recommends
        };
        out.push(Req {
            name,
            at_least: r.at_least,
            kind,
        });
    }
    Ok(out)
}
