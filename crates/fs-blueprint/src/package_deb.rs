//! Pattern: Adapter (the crates `ar`, `tar` and `flate2` behind one small object: an `RpmSpec` in, a `.deb` file out; the spec is the one description of a package, as for the RPM and the MSI).
//!
//! A `.deb` is an `ar` archive with three members in this order: `debian-binary` (`2.0`), `control.tar.gz` (`control`, `md5sums`, `conffiles`) and `data.tar.gz`. The rules of the
//! relations: `Requires` is `Depends`, `Recommends` stays `Recommends`, `Obsoletes: x < v` is `Replaces: x (<< v)` plus `Breaks: x (<< v)`, `Provides` and `Conflicts` keep their word.
//! No C library (gzip only, as for the RPM), no signing (the CI signs the file and writes the detached `.asc`). Same input and `source_date` give the same bytes.

use crate::package_deb_tar::{control_tar, data_tar};
use crate::package_format::PackageFormat;
use crate::rpm_spec::{ReqKind, RpmSpec};
use std::path::{Path, PathBuf};

/// The `Maintainer` field the format requires (the public address of the project).
pub const MAINTAINER: &str = "FreeSynergy <support@freesynergy.net>";

/// The deb container.
pub struct DebFormat;

/// `noarch` is `all`; the two CPUs the CI builds are `amd64` and `arm64`.
fn deb_arch(rpm_arch: &str) -> Result<&'static str, String> {
    match rpm_arch {
        "noarch" => Ok("all"),
        "x86_64" => Ok("amd64"),
        "aarch64" => Ok("arm64"),
        other => Err(format!("deb: no Debian architecture for {other}")),
    }
}

/// A package name, a version part or a relation word that cannot break a line of the control file: no space, no line break, only what Debian policy allows.
fn plain(what: &str, word: &str, extra: &str) -> Result<(), String> {
    let ok = !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if ok {
        Ok(())
    } else {
        Err(format!(
            "deb: {what} {word:?} is not allowed in a control file"
        ))
    }
}

/// An RPM capability `fs-frontend(probe)` has no Debian spelling (no brackets in a package name): it becomes the virtual package `fs-frontend-probe`, the same word on both sides of a relation (Provides and Requires pass through here).
fn deb_name(name: &str) -> String {
    match name.strip_suffix(')').and_then(|n| n.split_once('(')) {
        Some((base, inner)) if !base.is_empty() && !inner.is_empty() => format!("{base}-{inner}"),
        _ => name.to_string(),
    }
}

fn relation(name: &str, op: &str, version: Option<&str>) -> Result<String, String> {
    let name = deb_name(name);
    let name = name.as_str();
    plain("package name", name, "+-.")?;
    match version {
        Some(v) => {
            plain("version", v, "+-.~:")?;
            Ok(format!("{name} ({op} {v})"))
        }
        None => Ok(name.to_string()),
    }
}

/// The text of the `control` file. `installed_kib` is the size of the data in KiB (rounded up).
fn control(spec: &RpmSpec, arch: &str, installed_kib: u64) -> Result<String, String> {
    plain("package name", &spec.name, "+-.")?;
    plain("version", &spec.version, "+-.~")?;
    plain("revision", &spec.release, "+.~")?;
    let list = |kind: ReqKind| -> Result<Vec<String>, String> {
        spec.requires
            .iter()
            .filter(|r| r.kind == kind)
            .map(|r| relation(&r.name, ">=", r.at_least.as_deref()))
            .collect()
    };
    let mut f = vec![
        format!("Package: {}", spec.name),
        format!("Version: {}-{}", spec.version, spec.release),
        format!("Architecture: {arch}"),
        format!("Maintainer: {MAINTAINER}"),
        format!("Installed-Size: {installed_kib}"),
    ];
    let mut field = |key: &str, v: Vec<String>| {
        if !v.is_empty() {
            f.push(format!("{key}: {}", v.join(", ")));
        }
    };
    field("Depends", list(ReqKind::Requires)?);
    field("Recommends", list(ReqKind::Recommends)?);
    field(
        "Provides",
        spec.provides
            .iter()
            .map(|(n, v)| relation(n, "=", Some(v)))
            .collect::<Result<_, _>>()?,
    );
    let older: Vec<String> = spec
        .obsoletes
        .iter()
        .map(|o| relation(&o.name, "<<", Some(&o.below)))
        .collect::<Result<_, _>>()?;
    field("Replaces", older.clone());
    field("Breaks", older);
    field(
        "Conflicts",
        spec.conflicts
            .iter()
            .map(|n| relation(n, "", None))
            .collect::<Result<_, _>>()?,
    );
    f.push("Section: misc".into());
    f.push("Priority: optional".into());
    if let Some(u) = &spec.url {
        if u.chars().any(char::is_whitespace) {
            return Err(format!("deb: the address {u:?} has a space or line break"));
        }
        f.push(format!("Homepage: {u}"));
    }
    f.push(format!(
        "Description: {}",
        spec.summary
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    ));
    for line in spec.description.lines() {
        // an extended line starts with a space; an empty one is a single dot
        f.push(if line.trim().is_empty() {
            " .".into()
        } else {
            format!(" {}", line.trim_end())
        });
    }
    Ok(f.join("\n") + "\n")
}

impl DebFormat {
    /// The file name `<name>_<version>-<release>_<arch>.deb` (the form the apt channel script `build-apt.sh` reads).
    ///
    /// # Errors
    /// A text when the CPU has no Debian name.
    pub fn file_name(spec: &RpmSpec) -> Result<String, String> {
        Ok(format!(
            "{}_{}-{}_{}.deb",
            spec.name,
            spec.version,
            spec.release,
            deb_arch(&spec.arch)?
        ))
    }

    /// The bytes of the `.deb` of a spec.
    ///
    /// # Errors
    /// A text when a value is not allowed in a control file or a place is not clean.
    pub fn bytes(spec: &RpmSpec) -> Result<Vec<u8>, String> {
        let arch = deb_arch(&spec.arch)?;
        let mtime = spec.source_date.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(0))
        });
        let (data, sums, kib) = data_tar(spec, mtime)?;
        let ctl = control_tar(spec, &control(spec, arch, kib)?, &sums, mtime)?;
        let mut ar = ar::Builder::new(Vec::new());
        for (name, body) in [
            ("debian-binary", b"2.0\n".to_vec()),
            ("control.tar.gz", ctl),
            ("data.tar.gz", data),
        ] {
            let mut h = ar::Header::new(name.as_bytes().to_vec(), body.len() as u64);
            h.set_mtime(u64::from(mtime));
            h.set_uid(0);
            h.set_gid(0);
            h.set_mode(0o100_644);
            ar.append(&h, body.as_slice())
                .map_err(|e| format!("deb: {name}: {e}"))?;
        }
        ar.into_inner().map_err(|e| format!("deb: ar: {e}"))
    }
}

impl PackageFormat for DebFormat {
    fn word(&self) -> &'static str {
        "deb"
    }
    fn write_into(&self, spec: &RpmSpec, dir: &Path) -> Result<PathBuf, String> {
        let bytes = Self::bytes(spec)?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(Self::file_name(spec)?);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }
}
