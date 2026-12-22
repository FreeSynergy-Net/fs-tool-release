//! Shared helpers of the kit rows: real `.crate` archives built in the test, a folder of crate files, a world of import rows.

use std::collections::BTreeMap;
use std::io::Write;

use fs_tool_index_generator::{CrateFiles, ImportRow, Row};
use sha2::{Digest, Sha256};

pub struct Folder(pub BTreeMap<(String, String), Vec<u8>>);
impl CrateFiles for Folder {
    fn bytes(&self, name: &str, version: &str) -> Option<Vec<u8>> {
        self.0
            .get(&(name.to_string(), version.to_string()))
            .cloned()
    }
}

pub fn crate_bytes(name: &str, version: &str, deps: &str) -> Vec<u8> {
    crate_bytes_with(name, version, "", deps)
}

/// As [`crate_bytes`], with extra lines in the `[package]` table (`links = ...`, `rust-version = ...`).
pub fn crate_bytes_with(name: &str, version: &str, package_extra: &str, deps: &str) -> Vec<u8> {
    let manifest = format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2021\"\n{package_extra}\n[dependencies]\n{deps}\n");
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(manifest.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    tar.append_data(
        &mut header,
        format!("{name}-{version}/Cargo.toml"),
        manifest.as_bytes(),
    )
    .expect("append");
    let raw = tar.into_inner().expect("tar");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&raw).expect("gz");
    gz.finish().expect("gz finish")
}

pub fn sha(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

pub fn world(entries: &[(&str, &str, &str)]) -> (Folder, Vec<ImportRow>) {
    let mut files = BTreeMap::new();
    let mut rows = Vec::new();
    for (name, version, deps) in entries {
        let bytes = crate_bytes(name, version, deps);
        rows.push(ImportRow {
            name: (*name).into(),
            version: (*version).into(),
            sha256: sha(&bytes),
        });
        files.insert(((*name).to_string(), (*version).to_string()), bytes);
    }
    (Folder(files), rows)
}

pub fn folder_of(path: &str, text: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(path.to_string(), text.to_string())])
}

pub fn crate_with_manifest_in(dir: &str, manifest: &str) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(manifest.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    tar.append_data(
        &mut header,
        format!("{dir}/Cargo.toml"),
        manifest.as_bytes(),
    )
    .expect("append");
    let raw = tar.into_inner().expect("tar");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&raw).expect("gz");
    gz.finish().expect("gz finish")
}

pub fn only_row(files: &BTreeMap<String, String>) -> Row {
    Row::from_line(
        files
            .values()
            .next()
            .expect("a file")
            .lines()
            .next()
            .expect("a line"),
    )
    .expect("a row")
}
