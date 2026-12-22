//! Pattern: Template Method (the part of `repo-init` that only a MODULE repo needs: a minimal Cargo workspace with one crate, so the Rust gates have a manifest, and the first CHANGELOG section).
//!
//! A module repo is a sheet (`commands.toml`) and its generated catalog; the one crate only carries it (the kind's code follows). Without a workspace
//! and a `CHANGELOG.md` with a first section the first `check` of a new module repo is red (no manifest; the release-plan probe cannot read the changelog).

use crate::repo_init::name_ok;

const LICENSE_MIT: &str = include_str!("../../../LICENSE-MIT");
const LICENSE_APACHE: &str = include_str!("../../../LICENSE-APACHE");
const CARGO_CONFIG: &str = include_str!("../../../.cargo/config.toml");
const CLIPPY: &str = "# Proper names used in docs; without this clippy::pedantic wants backticks around them.\ndoc-valid-idents = [\"..\", \"JSContact\", \"JSCalendar\", \"FreeSynergy\", \"CardDAV\", \"vCard\", \"iCalendar\", \"UUIDv7\", \"UTCDateTime\", \"LocalDateTime\", \"PatchObject\", \"AsyncAPI\", \"ActivityStreams\", \"AS2\", \"W3C\"]\n";
/// The oldest Rust the new crate promises (the MSRV floor of the gates; a card makes it data).
const MSRV: &str = "1.95";

/// The crate of a module repo: `fs-module-task` carries `fs-task`; any other `fs-<x>` repo carries `fs-<x>`.
#[must_use]
pub fn crate_of(repo: &str) -> String {
    repo.strip_prefix("fs-module-")
        .map_or_else(|| repo.to_string(), |x| format!("fs-{x}"))
}

/// The extra files of a module repo: `(path, content)`.
///
/// # Errors
/// A text when `krate` is not a crate name (`fs-`, lowercase, digits, dashes).
pub fn files(repo: &str, krate: &str) -> Result<Vec<(String, String)>, String> {
    if !name_ok(krate) {
        return Err(format!(
            "--crate must be a crate name (`fs-...`, lowercase), found {krate:?}"
        ));
    }
    let workspace = format!(
        "[workspace]\nresolver = \"2\"\nmembers = [\"crates/{krate}\"]\n\n[workspace.package]\nversion = \"0.1.0\"\nauthors = [\"FreeSynergy <support@freesynergy.net>\"]\nrepository = \"https://github.com/FreeSynergy-Net/{repo}\"\nedition = \"2024\"\nlicense = \"MIT OR Apache-2.0\"\nrust-version = \"{MSRV}\"\n"
    );
    let manifest = format!(
        "[package]\nname = \"{krate}\"\ndescription = \"The module {repo} of FreeSynergy: its catalog (the sheet's generated data); the kind's own code follows\"\nversion.workspace = true\nedition.workspace = true\nlicense.workspace = true\nauthors.workspace = true\nrepository.workspace = true\nrust-version.workspace = true\npublish = [\"freesynergy\"]\n\n[dependencies]\n"
    );
    let lib = format!(
        "//! `{krate}`: the module {repo}. Today the crate only carries the module's data; the code of its kind follows.\n//!\n//! Pattern: Facade - this file only names what the crate is; every rule of the kind is data in the sheet.\n\n#![deny(missing_docs)]\n#![warn(clippy::pedantic)]\n"
    );
    let changelog = "# Changelog\n\nVersion = tag.\n\n## 0.1.0\n\nWorking version, only lightly tested, may change.\n\n- First version (written with AI help, Claude Sonnet 5.5): the empty module repo with its CI callers and a workspace; the sheet follows.\n".to_string();
    Ok(vec![
        ("Cargo.toml".into(), workspace),
        (format!("crates/{krate}/Cargo.toml"), manifest),
        (format!("crates/{krate}/src/lib.rs"), lib),
        ("CHANGELOG.md".into(), changelog),
        (".gitignore".into(), "/target\n".into()),
        ("clippy.toml".into(), CLIPPY.into()),
        (".cargo/config.toml".into(), CARGO_CONFIG.into()),
        ("LICENSE-MIT".into(), LICENSE_MIT.into()),
        ("LICENSE-APACHE".into(), LICENSE_APACHE.into()),
    ])
}

/// The host name of a sheet module: `fs-module-game` is the module `game`; any other repo name is its own.
#[must_use]
pub fn host_name_of(repo: &str) -> String {
    repo.strip_prefix("fs-module-").unwrap_or(repo).to_string()
}

/// The release caller of a sheet module: the library caller with `kind: module` and the host name as title (no binaries; module data mode).
///
/// # Errors
/// A text when the library caller of the examples no longer has the two lines this turns.
pub fn sheet_release(library_release: &str, host: &str, repo: &str) -> Result<String, String> {
    let kind = "kind: library";
    let name = format!("name: {repo}");
    if !library_release.contains(kind) || !library_release.contains(&name) {
        return Err("the release caller of the examples has no `kind: library` or `name: <repo>` line to turn into a sheet module".into());
    }
    Ok(library_release
        .replace(kind, "kind: module")
        .replace(&name, &format!("name: {host}")))
}

/// The files of a SHEET module repo (module data mode: no Cargo.toml, no Cargo.lock, no `.rs`): `(path, content)`.
///
/// # Errors
/// A text when `host` is not a module name (`[a-z0-9-]`).
pub fn sheet_files(repo: &str, host: &str) -> Result<Vec<(String, String)>, String> {
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!(
            "the module name must be lowercase letters, digits and dashes, found {host:?}"
        ));
    }
    let sheet = format!(
        "# Source of the {host} module's catalog (`fs-blueprint commands`): the kinds of the module as DATA on the object layer.\nmodule = \"{host}\"\ncontract = \"{host}\"\ncontract_version = \"0.1.0\"\nscope = \"own-contract\"\nform_source_level = 2\nprovides = [\"{host}\"]\ncommands = []\n"
    );
    let metainfo = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<component type=\"addon\">\n  <id>net.freesynergy.{host}</id>\n  <name>{repo}</name>\n  <summary>The {host} module (summary to be written)</summary>\n  <metadata_license>CC0-1.0</metadata_license>\n  <project_license>MIT OR Apache-2.0</project_license>\n  <description>\n    <p>The {host} module (description to be written)</p>\n    <p>Offers: (to be written)</p>\n    <p>Needs: the object host (fs-module-host) and the settings module.</p>\n  </description>\n  <releases>\n    <release version=\"0.1.0\"/>\n  </releases>\n</component>\n"
    );
    let changelog = format!("# Changelog\n\nVersion = tag.\n\n## 0.1.0\n\nWorking version, only lightly tested, may change.\n\n- First version (written with AI help, Claude Sonnet 5.5): the empty sheet module {repo} with its CI callers; the sheet follows.\n");
    Ok(vec![
        ("commands.toml".into(), sheet),
        ("metainfo.xml".into(), metainfo),
        ("CHANGELOG.md".into(), changelog),
        (".gitignore".into(), "/target\n".into()),
        ("LICENSE-MIT".into(), LICENSE_MIT.into()),
        ("LICENSE-APACHE".into(), LICENSE_APACHE.into()),
    ])
}
