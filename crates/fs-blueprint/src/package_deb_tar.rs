//! Pattern: Builder (the two tar archives of a `.deb`: `data.tar.gz` of the files, folders and links of the spec, and `control.tar.gz` with `control`, `conffiles` and `md5sums`; the `ar` wrapping is `package_deb`).
//!
//! Every member is written with owner root, the group root and the mtime of the spec (`--source-date`), so the same spec gives the same bytes.

use crate::rpm_spec::RpmSpec;
use md5::{Digest, Md5};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write;

pub(crate) fn gzip(bytes: &[u8], mtime: u32) -> Result<Vec<u8>, String> {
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
pub(crate) fn data_tar(spec: &RpmSpec, mtime: u32) -> Result<(Vec<u8>, String, u64), String> {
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

pub(crate) fn control_tar(
    spec: &RpmSpec,
    text: &str,
    sums: &str,
    mtime: u32,
) -> Result<Vec<u8>, String> {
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
