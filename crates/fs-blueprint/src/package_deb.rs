//! Pattern: Adapter (the crates `ar`, `tar` and `flate2` behind one small object: an `RpmSpec` in, a `.deb` file out; the spec is the one description of a package, as for the RPM and the MSI).
//!
//! A `.deb` is an `ar` archive with three members in this order: `debian-binary` (`2.0`), `control.tar.gz` (`control`, `md5sums`, `conffiles`) and `data.tar.gz`. The rules of the
//! relations: `Requires` is `Depends`, `Recommends` stays `Recommends`, `Obsoletes: x < v` is `Replaces: x (<< v)` plus `Breaks: x (<< v)`, `Provides` and `Conflicts` keep their word.
//! No C library (gzip only, as for the RPM), no signing (the CI signs the file and writes the detached `.asc`). Same input and `source_date` give the same bytes.

use crate::package_format::PackageFormat;
use crate::rpm_spec::{ReqKind, RpmSpec};
use md5::{Digest, Md5};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;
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

fn relation(name: &str, op: &str, version: Option<&str>) -> Result<String, String> {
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

fn gzip(bytes: &[u8], mtime: u32) -> Result<Vec<u8>, String> {
    let mut z = flate2::GzBuilder::new()
        .mtime(mtime)
        .write(Vec::new(), flate2::Compression::best());
    z.write_all(bytes).map_err(|e| format!("deb: gzip: {e}"))?;
    z.finish().map_err(|e| format!("deb: gzip: {e}"))
}

fn header(
    path: &str,
    kind: tar::EntryType,
    mode: u32,
    size: u64,
    mtime: u32,
) -> Result<tar::Header, String> {
    let mut h = tar::Header::new_gnu();
    h.set_path(path).map_err(|e| format!("deb: {path}: {e}"))?;
    h.set_entry_type(kind);
    h.set_mode(mode);
    h.set_size(size);
    h.set_mtime(u64::from(mtime));
    h.set_uid(0);
    h.set_gid(0);
    h.set_username("root").map_err(|e| format!("deb: {e}"))?;
    h.set_groupname("root").map_err(|e| format!("deb: {e}"))?;
    h.set_cksum();
    Ok(h)
}

/// `./usr/share/x` for `/usr/share/x`; a folder gets a closing `/`.
fn member(dest: &str, dir: bool) -> Result<String, String> {
    if !dest.starts_with('/') || dest.split('/').any(|p| p == "..") || dest.contains('\n') {
        return Err(format!(
            "deb: the place {dest:?} must be absolute and clean"
        ));
    }
    let mut p = format!(".{dest}");
    if dir && !p.ends_with('/') {
        p.push('/');
    }
    Ok(p)
}

/// The data archive, the `md5sums` text and the size in KiB. Folders above the package's own files are added (as `dpkg-deb` expects them), once each.
fn data_tar(spec: &RpmSpec, mtime: u32) -> Result<(Vec<u8>, String, u64), String> {
    let mut tar = tar::Builder::new(Vec::new());
    let (mut sums, mut bytes_total) = (String::new(), 0u64);
    // every folder of the package with its mode: the own folders of the spec keep theirs, the ones above them are 0755
    let mut dirs: BTreeMap<String, u32> = BTreeMap::new();
    let above = |dest: &str| -> Vec<String> {
        let parts: Vec<&str> = dest.trim_matches('/').split('/').collect();
        (1..parts.len())
            .map(|n| format!("/{}", parts[..n].join("/")))
            .collect()
    };
    for place in spec
        .files
        .iter()
        .map(|f| &f.dest)
        .chain(spec.links.iter().map(|l| &l.dest))
    {
        for d in above(place) {
            dirs.entry(d).or_insert(0o755);
        }
    }
    for f in spec.files.iter().filter(|f| f.bytes.is_none()) {
        dirs.insert(f.dest.trim_end_matches('/').to_string(), u32::from(f.mode));
    }
    for (d, mode) in &dirs {
        let h = header(
            &member(d, true)?,
            tar::EntryType::Directory,
            *mode,
            0,
            mtime,
        )?;
        tar.append(&h, std::io::empty())
            .map_err(|e| format!("deb: {d}: {e}"))?;
    }
    let mut files: Vec<_> = spec.files.iter().filter(|f| f.bytes.is_some()).collect();
    files.sort_by(|a, b| a.dest.cmp(&b.dest));
    for f in files {
        let bytes = f.bytes.as_deref().unwrap_or_default();
        let path = member(&f.dest, false)?;
        let h = header(
            &path,
            tar::EntryType::Regular,
            u32::from(f.mode),
            bytes.len() as u64,
            mtime,
        )?;
        tar.append(&h, bytes)
            .map_err(|e| format!("deb: {path}: {e}"))?;
        let _ = writeln!(sums, "{:x}  {}", Md5::digest(bytes), &path[2..]);
        bytes_total += bytes.len() as u64;
    }
    let mut links: Vec<_> = spec.links.iter().collect();
    links.sort_by(|a, b| a.dest.cmp(&b.dest));
    for l in links {
        let path = member(&l.dest, false)?;
        let mut h = header(&path, tar::EntryType::Symlink, 0o777, 0, mtime)?;
        h.set_link_name(&l.target)
            .map_err(|e| format!("deb: {path}: {e}"))?;
        h.set_cksum(); // the link name is part of the header: sum again
        tar.append(&h, std::io::empty())
            .map_err(|e| format!("deb: {path}: {e}"))?;
    }
    let raw = tar.into_inner().map_err(|e| format!("deb: tar: {e}"))?;
    Ok((gzip(&raw, mtime)?, sums, bytes_total.div_ceil(1024)))
}

fn control_tar(spec: &RpmSpec, text: &str, sums: &str, mtime: u32) -> Result<Vec<u8>, String> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut add = |name: &str, body: &str| -> Result<(), String> {
        let h = header(
            name,
            tar::EntryType::Regular,
            0o644,
            body.len() as u64,
            mtime,
        )?;
        tar.append(&h, body.as_bytes())
            .map_err(|e| format!("deb: {name}: {e}"))
    };
    add("./control", text)?;
    let conf: Vec<&str> = spec
        .files
        .iter()
        .filter(|f| f.config && f.bytes.is_some())
        .map(|f| f.dest.as_str())
        .collect();
    if !conf.is_empty() {
        add("./conffiles", &(conf.join("\n") + "\n"))?;
    }
    if !sums.is_empty() {
        add("./md5sums", sums)?;
    }
    let raw = tar.into_inner().map_err(|e| format!("deb: tar: {e}"))?;
    gzip(&raw, mtime)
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
