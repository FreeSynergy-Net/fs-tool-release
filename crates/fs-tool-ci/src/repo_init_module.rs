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
    // A sheet module ships a signed noarch RPM and one Windows MSI: the called workflow asks for id-token, attestations and packages (the container job too, GitHub
    // checks it even when skipped); the library caller of the examples grants all of it since 23.12.2026 (test workflows_caller_permissions), so nothing is widened here:
    // an example that grants less is refused, never silently widened.
    let grant = "    permissions:\n      actions: read\n      contents: write\n      id-token: write\n      attestations: write\n      packages: write\n";
    if !library_release.contains(grant) {
        return Err("the release caller of the examples has no job `permissions:` block with actions, contents, id-token, attestations and packages (what the central release asks for)".into());
    }
    // The three lines below are appended at the END of the text: that is only right while the example ends inside `with:` and holds
    // no `secrets:` of its own. Anything else is refused, never mis-edited.
    let after_with = library_release
        .split_once("\n    with:\n")
        .map(|(_, rest)| rest)
        .ok_or("the release caller of the examples has no job `with:` block")?;
    let outside = after_with.lines().any(|l| {
        !l.trim().is_empty() && !l.trim_start().starts_with('#') && !l.starts_with("      ")
    });
    if library_release.contains("secrets:") || outside {
        return Err("the release caller of the examples has a `secrets:` or a job key after `with:`; the sheet module lines cannot be appended safely".into());
    }
    let body = library_release
        .split_once("\nname: release")
        .map_or(library_release, |(_, rest)| rest);
    let mut caller = format!(
        "# Release of the sheet module `{host}` on a version tag: a signed noarch RPM and one Windows MSI of `fs-blueprint package module` (module data mode: no binary, no Cargo).\n# Every tag vX.Y.Z creates the release; the tag, `metainfo.xml` and the first CHANGELOG heading say one version (checked before the tag).\n# The called workflow can only have the rights its caller grants and gets the signing secrets only when they are passed by name.\n# Pin to a full commit SHA of a reviewed state of fs-tool-release (NOT @main).\nname: release{body}"
    )
    .replace(kind, "kind: module")
    .replace(&name, &format!("name: {host}"))
    .replace(
        "# library mode must be asked for; an empty `binaries` without it is an error (no silent release without packages)",
        "# module data mode: a sheet module has no binary (commands.toml + metainfo.xml, no Cargo.toml)",
    );
    if !caller.ends_with('\n') {
        caller.push('\n');
    }
    caller.push_str("      macos: false                   # a sheet module has no macOS build\n      windows-targets: \"x86_64\"       # the one Windows MSI\n    secrets:\n      GPG_PRIVATE_KEY: ${{ secrets.GPG_PRIVATE_KEY }}\n      GPG_PASSPHRASE: ${{ secrets.GPG_PASSPHRASE }}\n");
    Ok(caller)
}

/// The release caller of a program repo WITHOUT Rust (`fs-<name>`: description files only, `program.toml`, no Cargo.toml): the library caller turned to `kind: data`
/// with the repository name as title, the same rights and the signing secrets by name (a signed noarch RPM and one Windows MSI of the program package).
///
/// # Errors
/// A text when the library caller of the examples no longer has the lines this turns (the same refusals as [`sheet_release`]).
pub fn program_release(library_release: &str, repo: &str) -> Result<String, String> {
    let sheet = sheet_release(library_release, repo, repo)?;
    let body = sheet
        .split_once("\nname: release")
        .map(|(_, rest)| rest)
        .ok_or("the turned release caller has no `name: release` line")?;
    let body = body
        .replace("kind: module", "kind: data")
        .replace(
            "# module data mode: a sheet module has no binary (commands.toml + metainfo.xml, no Cargo.toml)",
            "# data mode: a program without Rust has no binary (program.toml, forms, texts; no Cargo.toml)",
        )
        .replace(
            "# a sheet module has no macOS build",
            "# a program package has no macOS build",
        );
    Ok(format!(
        "# Release of the program `{repo}` (a repo of descriptions, no Rust) on a version tag: a signed noarch RPM and one Windows MSI of the program package.\n# Every tag vX.Y.Z creates the release; the tag and `[program] version` of `program.toml` say one version (checked before the tag).\n# The called workflow can only have the rights its caller grants and gets the signing secrets only when they are passed by name.\n# Pin to a full commit SHA of a reviewed state of fs-tool-release (NOT @main).\nname: release{body}\n"
    ))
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

#[cfg(test)]
mod tests;
