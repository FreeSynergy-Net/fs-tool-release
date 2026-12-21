//! Pattern: Adapter – the `[package.metadata.generate-rpm] assets` of a cargo package (the ONE file list of rpm and deb) read as the extra files of the MSI of an app, so the three formats cannot drift apart.
//!
//! Before this, an app MSI held only the binaries and `--check-shipped` found nothing on Windows (starter 0.15.1). Mapping (the folder words are those of the RPM, as in `package_msi_art::place`):
//! `/usr/share/freesynergy/<rest>` becomes `<anchor>\<rest>`, `/usr/share/licenses/<package>/<file>` becomes `<anchor>\licenses\<package>\<file>`. The binary (`/usr/bin`), the desktop file, the metainfo file and the icon of the Linux desktop have no meaning in the Windows anchor and are left out; every other destination is refused, never dropped silently.
//! A source may carry one `*` folder (`packaging/dates/*/names.blob`): the folders found are kept below the destination, as `cargo-generate-rpm` does. A pattern that matches nothing gives no file and a note (the data of a Linux-only prepare step is absent on Windows by design).

use crate::package_msi::Entry;
use std::path::{Path, PathBuf};

/// The destinations of the Linux desktop that have no place in the anchor.
const LEFT_OUT: [&str; 4] = [
    "/usr/bin/",
    "/usr/share/applications/",
    "/usr/share/metainfo/",
    "/usr/share/icons/",
];
const SHARE: &str = "/usr/share/freesynergy/";
const LICENCES: &str = "/usr/share/licenses/";

/// The extra entries of an app and the notes about patterns that matched nothing.
pub struct AppAssets {
    pub entries: Vec<Entry>,
    pub notes: Vec<String>,
}

/// Whether `path` stays below its start: no `..` part, no empty or drive-like part, not absolute (in `/` or `\` form).
fn stays_below(path: &str) -> bool {
    !path.starts_with(['/', '\\'])
        && path
            .split(['/', '\\'])
            .all(|part| part != ".." && !part.contains(':'))
}

/// Where one destination (of a file below a folder) lies below the anchor; `None` = left out.
fn place(dest: &str) -> Result<Option<String>, String> {
    if LEFT_OUT.iter().any(|p| dest.starts_with(p)) {
        return Ok(None);
    }
    if let Some(rest) = dest.strip_prefix(SHARE) {
        if !stays_below(rest) {
            return Err(format!("destination {dest} leaves the anchor"));
        }
        return Ok(Some(rest.to_string()));
    }
    if let Some(rest) = dest.strip_prefix(LICENCES) {
        if !stays_below(rest) {
            return Err(format!("destination {dest} leaves the anchor"));
        }
        return Ok(Some(format!("licenses/{rest}")));
    }
    Err(format!("no Windows place for {dest}"))
}

/// The files a `source` names: the file itself, or those of a pattern with one `*` folder (`(relative path below the static prefix, file)`).
fn expand(root: &Path, source: &str) -> Result<Vec<(String, PathBuf)>, String> {
    if !stays_below(source) {
        return Err(format!(
            "asset {source}: the source leaves the working folder"
        ));
    }
    let Some((head, tail)) = source.split_once("/*/") else {
        let file = root.join(source);
        if !file.is_file() {
            return Err(format!("asset {source}: {} is not a file", file.display()));
        }
        let name = source.rsplit('/').next().unwrap_or(source);
        return Ok(vec![(name.to_string(), file)]);
    };
    let dir = root.join(head);
    let mut found = Vec::new();
    if let Ok(read) = std::fs::read_dir(&dir) {
        for e in read.flatten() {
            let file = e.path().join(tail);
            if file.is_file() {
                found.push((format!("{}/{tail}", e.file_name().to_string_lossy()), file));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Reads the assets of `cargo_toml` (no table = none); the sources are read from below `root` (the folder `cargo-generate-rpm` reads them from: the workspace root).
///
/// # Errors
/// A text when the file cannot be read, an asset is malformed, a named file is missing or a destination has no place on Windows.
pub fn app_assets(cargo_toml: &Path, root: &Path) -> Result<AppAssets, String> {
    let text = std::fs::read_to_string(cargo_toml)
        .map_err(|e| format!("{}: {e}", cargo_toml.display()))?;
    let doc: toml::Table = text
        .parse()
        .map_err(|e| format!("{}: {e}", cargo_toml.display()))?;
    let list = doc
        .get("package")
        .and_then(|p| p.get("metadata"))
        .and_then(|m| m.get("generate-rpm"))
        .and_then(|g| g.get("assets"))
        .and_then(toml::Value::as_array);
    let mut out = AppAssets {
        entries: Vec::new(),
        notes: Vec::new(),
    };
    for a in list.into_iter().flatten() {
        let field = |k: &str| a.get(k).and_then(toml::Value::as_str);
        let (Some(source), Some(dest)) = (field("source"), field("dest")) else {
            return Err(format!(
                "{}: an asset needs source and dest",
                cargo_toml.display()
            ));
        };
        if source.starts_with("target/") {
            continue; // the built binary: the app entry brings it
        }
        let files = expand(root, source)?;
        if files.is_empty() {
            out.notes
                .push(format!("asset {source}: matches nothing, left out"));
            continue;
        }
        for (below, file) in files {
            let full = if dest.ends_with('/') {
                format!("{dest}{below}")
            } else {
                dest.to_string()
            };
            let Some(rel) = place(&full)? else { continue };
            out.entries.push(Entry {
                rel,
                source: file.to_string_lossy().replace('/', "\\"),
            });
        }
    }
    Ok(out)
}
