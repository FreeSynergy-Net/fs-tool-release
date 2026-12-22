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
