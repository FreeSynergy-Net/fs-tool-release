//! Pattern: Specification – the named shape `registry-switch` of the frozen repos (no I/O): a head that changes only the address of our crate
//! repository in `.cargo/config.toml` and the source lines of `Cargo.lock` (every package name, version and checksum equal) is not a pin.
//!
//! The two addresses are DATA: `data/registry-address.toml` of this build (`[[old-registry]]` and `[[registry]]`), never the repo being landed.
//! The text rules are those of `fs-ci pin-deps --registry` (`fs_tool_sys::registry_switch`): the guard accepts exactly what the tool writes.
//! A switch plus one bumped version, or a config switch plus a changed `[patch]`, does not equal the tool's output and stays a pin.

use fs_tool_sys::registry_switch::Switch;

use crate::frozen_repos::FileChange;

/// The addresses as shipped with this build (one place for the whole tool).
const ADDRESSES: &str = include_str!("../../../data/registry-address.toml");

/// The switch of this build.
///
/// # Errors
/// The data file does not hold exactly one `[[registry]]` and one `[[old-registry]]` with a `url`, or an address is refused.
pub fn shipped() -> Result<Switch, String> {
    let doc: toml::Table = ADDRESSES
        .parse()
        .map_err(|e| format!("registry-address.toml: {e}"))?;
    let one = |key: &str| -> Result<String, String> {
        match doc
            .get(key)
            .and_then(toml::Value::as_array)
            .map(Vec::as_slice)
        {
            Some([row]) => row
                .get("url")
                .and_then(toml::Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("registry-address.toml: [[{key}]] has no url")),
            _ => Err(format!(
                "registry-address.toml: exactly one [[{key}]] is needed"
            )),
        }
    };
    Switch::new(&one("old-registry")?, &one("registry")?)
}

/// Whether this one change is exactly the registry switch (a `Cargo.lock` at any depth or a `.cargo/config(.toml)`); anything else, or a file
/// without both texts, is not.
#[must_use]
pub fn is_registry_switch(change: &FileChange, switch: &Switch) -> bool {
    let (Some(old), Some(new)) = (&change.old, &change.new) else {
        return false;
    };
    let name = change.path.rsplit('/').next().unwrap_or(&change.path);
    if name == "Cargo.lock" {
        return switch.lock_is_switch(old, new);
    }
    let in_cargo_dir = change.path.rsplit('/').nth(1) == Some(".cargo");
    in_cargo_dir && (name == "config" || name == "config.toml") && switch.config_is_switch(old, new)
}
