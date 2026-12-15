//! Pattern: Template method – one `WiX` skeleton (`render`; `replaces` adds rows of the Upgrade table, an Adapter manifest to MSI relation as `package_rpm` does for `Obsoletes`), the kind (app, module, data) only fills in the target folder and the file list; the file list of a module or data package is the one of the RPM (`RpmSpec`), mapped by an Adapter to the Windows layout. Deviation: a function with an enum instead of subclasses (no state, three fixed cases).
//!
//! Links of an `RpmSpec` have no place in an MSI: a Windows package gets no command `fs-<name>` yet (open).
//!
//! ADR 0051 (Nachtrag 2026-11-30, Windows MSI per kind; accepted 2026-12-15) and `ENTSCHEID-schnitt` (3): one MSI per machine below the anchor `C:\Program Files\FreeSynergy\`.
//! app → `FreeSynergy\<bin>.exe`, module → `FreeSynergy\modules\<name>\service.exe` (+ `catalog\`, texts), data → `FreeSynergy\programs\<name>\`.
//! No `Permission` element anywhere: files inherit the folder rights of `Program Files` (measured in WH0: owner SYSTEM, users read and execute only).
//! The `UpgradeCode` is fixed per kind and name (UUID version 5): the same package of a later version replaces the old one, a different package never does.
//! `replaces` of the manifest: one `<Upgrade>` row per old product (its `UpgradeCode` made by `upgrade_code` from the kind and the package name, versions 0.0.0 up to but not including `below`), next to the `MajorUpgrade` of the own line. Only an old MSI of that `UpgradeCode` is touched; none ever built means the row does nothing.

use crate::msi_upgrade::Replaced;
use crate::package_module::{MODULES_LIBEXEC, MODULES_SHARE};
use crate::package_rpm::PROGRAMS_DIR;
use crate::rpm_spec::RpmSpec;
use std::fmt::Write as _;
use std::path::Path;
use uuid::Uuid;

/// The kinds of release package that get an MSI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    App,
    Module,
    Data,
}

impl Art {
    /// `app`, `module` or `data`.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "app" => Some(Self::App),
            "module" => Some(Self::Module),
            "data" => Some(Self::Data),
            _ => None,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::App => "app",
            Self::Module => "module",
            Self::Data => "data",
        }
    }

    /// The folders below `ProgramFiles64Folder` (the anchor first) in which the files of the package lie.
    fn root(self, name: &str) -> Vec<String> {
        let mut r = vec!["FreeSynergy".to_string()];
        match self {
            Self::App => {}
            Self::Module => r.extend(["modules".into(), name.into()]),
            Self::Data => r.extend(["programs".into(), name.into()]),
        }
        r
    }
}

/// One file of the MSI: its place below the root folder (forward slashes) and where `WiX` reads it from.
pub struct Entry {
    pub rel: String,
    /// The `Source` of the `File` element, with `WiX` variables (`$(var.Stage)\service.exe`).
    pub source: String,
}

/// A file that has to lie in the stage folder (the source of `light`).
pub struct Staged {
    pub rel: String,
    pub bytes: Vec<u8>,
}

/// The fixed `UpgradeCode` of a package: UUID v5 of `kind:name` in the URL namespace of the project.
#[must_use]
pub fn upgrade_code(art: Art, name: &str) -> String {
    let key = format!("https://freesynergy.net/msi-upgrade/{}/{name}", art.word());
    Uuid::new_v5(&Uuid::NAMESPACE_URL, key.as_bytes())
        .hyphenated()
        .to_string()
        .to_uppercase()
}

/// The Windows place of one RPM destination, `None` for a folder or a file that has no meaning on Windows (`.desktop`).
fn place(art: Art, inner: &str, dest: &str) -> Result<Option<String>, String> {
    let (base, own) = match art {
        Art::Module => (format!("{MODULES_LIBEXEC}/{inner}"), "service"),
        Art::Data => (format!("{PROGRAMS_DIR}/{inner}"), ""),
        Art::App => return Err("an app has no RPM file list".into()),
    };
    if let Some(rest) = dest.strip_prefix(&format!("{base}/")) {
        return Ok(Some(if rest == own {
            format!("{rest}.exe")
        } else {
            rest.to_string()
        }));
    }
    if dest == format!("{MODULES_SHARE}/{inner}.metainfo.xml") {
        return Ok(Some("metainfo.xml".into()));
    }
    if let Some(file) = dest
        .strip_prefix("/usr/share/licenses/")
        .and_then(|r| r.split_once('/'))
        .map(|(_, f)| f)
    {
        return Ok(Some(file.into()));
    }
    if dest.ends_with(".desktop") && dest.starts_with("/usr/share/applications/") {
        return Ok(None);
    }
    // a file we know no place for is refused, never dropped silently
    Err(format!("no Windows place for {dest}"))
}

/// The files of a module or data package as the stage folder holds them (`inner` = the module or program name).
///
/// # Errors
/// A text when a file of the RPM has no place on Windows.
pub fn staged(art: Art, inner: &str, spec: &RpmSpec) -> Result<Vec<Staged>, String> {
    let mut out = Vec::new();
    for f in &spec.files {
        let Some(bytes) = &f.bytes else { continue };
        if let Some(rel) = place(art, inner, &f.dest)? {
            out.push(Staged {
                rel,
                bytes: bytes.clone(),
            });
        }
    }
    Ok(out)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The `WiX` source (`main.wxs`). Variables the caller gives to `candle`: `Version` (x.y.z) always; `name` is the package (`UpgradeCode`), `inner` the module or program name (the folder); `Stage` for module and data. `cargo wix` gives `Version` and `CargoTargetBinDir` for an app.
#[must_use]
pub fn render(
    art: Art,
    name: &str,
    inner: &str,
    product: &str,
    entries: &[Entry],
    old: &[Replaced],
) -> String {
    let mut sorted: Vec<&Entry> = entries.iter().collect();
    sorted.sort_by(|a, b| a.rel.cmp(&b.rel));
    let mut x = String::new();
    let _ = write!(
        x,
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- fs-release: generated by `fs-blueprint package msi {}`. Files inherit the rights of Program Files (no Permission element). -->\n\
<Wix xmlns=\"http://schemas.microsoft.com/wix/2006/wi\">\n  <Product Id=\"*\" Name=\"{}\" Language=\"1033\" Codepage=\"1252\" Version=\"$(var.Version)\" Manufacturer=\"FreeSynergy\" UpgradeCode=\"{}\">\n    <Package Description=\"{}\" Manufacturer=\"FreeSynergy\" InstallerVersion=\"500\" Compressed=\"yes\" InstallScope=\"perMachine\" Platform=\"x64\" />\n    <MajorUpgrade DowngradeErrorMessage=\"A newer version of [ProductName] is already installed.\" />\n",
        art.word(),
        esc(product),
        upgrade_code(art, name),
        esc(product)
    );
    // `replaces`: one Upgrade row per old product; `MajorUpgrade` above already schedules FindRelatedProducts and RemoveExistingProducts, which act on EVERY row without OnlyDetect.
    for (i, o) in old.iter().enumerate() {
        let _ = writeln!(
            x,
            "    <Upgrade Id=\"{}\">\n      <UpgradeVersion Minimum=\"0.0.0\" Maximum=\"{}\" IncludeMinimum=\"yes\" IncludeMaximum=\"no\" Property=\"FSREPLACED{}\" OnlyDetect=\"no\" />\n    </Upgrade>",
            o.code,
            esc(&o.below),
            i + 1
        );
    }
    x.push_str("    <MediaTemplate EmbedCab=\"yes\" />\n    <Directory Id=\"TARGETDIR\" Name=\"SourceDir\">\n      <Directory Id=\"ProgramFiles64Folder\">\n");
    let mut ids = Vec::new();
    let mut n = 0usize;
    dir(&mut x, &art.root(inner), &sorted, "", 4, &mut n, &mut ids);
    x.push_str("      </Directory>\n    </Directory>\n    <Feature Id=\"Main\" Title=\"Main\" Level=\"1\" Absent=\"disallow\">\n");
    for id in &ids {
        let _ = writeln!(x, "      <ComponentRef Id=\"{id}\" />");
    }
    x.push_str("    </Feature>\n  </Product>\n</Wix>\n");
    x
}

/// One folder level: the path of `chain` below the anchor (`prefix` = what is already walked, forward slashes) with its files and sub folders.
fn dir(
    x: &mut String,
    chain: &[String],
    all: &[&Entry],
    prefix: &str,
    depth: usize,
    n: &mut usize,
    ids: &mut Vec<String>,
) {
    let pad = "  ".repeat(depth);
    let Some((head, tail)) = chain.split_first() else {
        files_and_subs(x, all, prefix, depth, n, ids);
        return;
    };
    *n += 1;
    let _ = writeln!(x, "{pad}<Directory Id=\"r{n}\" Name=\"{}\">", esc(head));
    dir(x, tail, all, prefix, depth + 1, n, ids);
    let _ = writeln!(x, "{pad}</Directory>");
}

/// The files directly in `prefix` and, below them, the sub folders (every folder name is the next path word of an entry).
fn files_and_subs(
    x: &mut String,
    all: &[&Entry],
    prefix: &str,
    depth: usize,
    n: &mut usize,
    ids: &mut Vec<String>,
) {
    let pad = "  ".repeat(depth);
    let here = |e: &&Entry| e.rel.strip_prefix(prefix).map(str::to_string);
    let mut subs: Vec<String> = Vec::new();
    for e in all {
        let Some(rest) = here(e) else { continue };
        if let Some((d, _)) = rest.split_once('/') {
            if !subs.iter().any(|s| s == d) {
                subs.push(d.to_string());
            }
        } else {
            *n += 1;
            let id = format!("c{n}");
            let _ = writeln!(
                x,
                "{pad}<Component Id=\"{id}\" Guid=\"*\" Win64=\"yes\">\n{pad}  <File Id=\"f{n}\" Name=\"{}\" Source=\"{}\" KeyPath=\"yes\" />\n{pad}</Component>",
                esc(&rest),
                esc(&e.source)
            );
            ids.push(id);
        }
    }
    for d in subs {
        *n += 1;
        let _ = writeln!(x, "{pad}<Directory Id=\"d{n}\" Name=\"{}\">", esc(&d));
        files_and_subs(x, all, &format!("{prefix}{d}/"), depth + 1, n, ids);
        let _ = writeln!(x, "{pad}</Directory>");
    }
}

/// The entries of a staged package: the source is the stage folder (`$(var.Stage)`).
#[must_use]
pub fn stage_entries(files: &[Staged]) -> Vec<Entry> {
    files
        .iter()
        .map(|f| Entry {
            rel: f.rel.clone(),
            source: format!("$(var.Stage)\\{}", f.rel.replace('/', "\\")),
        })
        .collect()
}

/// The entries of an app: each binary lies next to the others in the anchor, read from the build folder of `cargo wix`.
#[must_use]
pub fn app_entries(bins: &[String]) -> Vec<Entry> {
    bins.iter()
        .map(|b| Entry {
            rel: format!("{b}.exe"),
            source: format!("$(var.CargoTargetBinDir)\\{b}.exe"),
        })
        .collect()
}

/// Writes `main.wxs` and, for module and data, the `stage` folder next to it.
///
/// # Errors
/// A text when a file cannot be written or a staged path leaves the stage folder.
pub fn write(dir: &Path, wxs: &str, files: &[Staged]) -> Result<(), String> {
    let put = |p: &Path, b: &[u8]| -> Result<(), String> {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(p, b).map_err(|e| format!("{}: {e}", p.display()))
    };
    for f in files {
        if f.rel.split('/').any(|p| p.is_empty() || p == "..") {
            return Err(format!("the stage path {:?} is not safe", f.rel));
        }
        put(&dir.join("stage").join(&f.rel), &f.bytes)?;
    }
    put(&dir.join("main.wxs"), wxs.as_bytes())
}
