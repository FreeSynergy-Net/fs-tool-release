//! Pattern: Adapter (the one line `host = ">= 0.2"` of a sheet-only module, plain data, becomes `Requires: fs-object-host >= 0.2` of its package).
//!
//! The version need of the host is written ONCE, in the sheet (cut CUT-installer-catalog section 10, D4); the package line is generated
//! from it, never typed twice. Only `>=` exists (no upper bound), the version is `x.y` or `x.y.z`.

use crate::form::{is_major_minor, is_semver};
use crate::rpm_spec::Req;
use serde_json::Value;
use std::path::Path;

/// The package that serves a sheet-only module (the shared object host).
pub const HOST_PACKAGE: &str = "fs-object-host";

/// The version in `>= x.y` / `>= x.y.z`, or `None` when the text says anything else.
#[must_use]
pub fn host_need(text: &str) -> Option<&str> {
    let version = text.strip_prefix(">= ")?;
    (is_major_minor(version) || is_semver(version)).then_some(version)
}

/// `Requires: fs-object-host >= <version>` from the `host` line of the sheet.
///
/// # Errors
/// A text when the line is not a string of the form `>= x.y` or `>= x.y.z`.
pub(crate) fn host_requirement(file: &Path, line: &Value) -> Result<Req, String> {
    let version = line.as_str().and_then(host_need).ok_or_else(|| {
        format!(
            "{}: host must say \">= x.y\" or \">= x.y.z\" (the oldest object host that serves the sheet), found {line}",
            file.display()
        )
    })?;
    Ok(Req {
        name: HOST_PACKAGE.into(),
        at_least: Some(version.into()),
        ..Req::default()
    })
}
