//! Pattern: Value object helpers (the small readers of the release objects: JSON text and flag, the two tag forms, the crate asset name).

use serde_json::Value;

use fs_tool_index_generator::valid_name;

pub(crate) fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("an API answer has no {key}"))
}

pub(crate) fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// Splits a tag: `v<version>` is a lockstep tag (no crate), `<crate>-v<version>` a per-crate tag; `None` for anything else.
pub(crate) fn split_tag(tag: &str) -> Option<(Option<&str>, &str)> {
    if let Some(version) = tag
        .strip_prefix('v')
        .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
    {
        return Some((None, version));
    }
    let at = tag.rfind("-v")?;
    let (krate, version) = (&tag[..at], &tag[at + 2..]);
    (!krate.is_empty() && version.starts_with(|c: char| c.is_ascii_digit()))
        .then_some((Some(krate), version))
}

/// Splits `<crate>-<version>.crate` for the version of the tag; `None` when the name does not have exactly that shape.
pub(crate) fn crate_name(asset: &str, version: &str) -> Option<String> {
    let name = asset
        .strip_suffix(&format!("-{version}.crate"))
        .filter(|n| valid_name(n))?;
    Some(name.to_string())
}
