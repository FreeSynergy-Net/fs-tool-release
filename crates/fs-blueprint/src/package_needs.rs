//! Pattern: Strategy (what a program package needs from another package: every kind of need - a module, a data set - is one object behind [`Requirement`]; a new kind is a new impl, the road stays untouched).

use crate::model::{Blueprint, Data, Module};
use crate::package_module::module_package;
use crate::package_rpm::{needs_package, version_nums};
use crate::package_set::KINDS;
use crate::rpm_spec::{Req, ReqKind};

/// One thing the program package depends on, resolved to a package name and a version floor.
pub(crate) trait Requirement {
    /// The `Requires`/`Recommends` row, or none when this need makes no package dependency (a display-only component, a recommended row another row already requires).
    ///
    /// # Errors
    /// A text when the name or the kind cannot be a package.
    fn requirement(&self, bp: &Blueprint) -> Result<Option<Req>, String>;
}

impl Requirement for Module {
    fn requirement(&self, bp: &Blueprint) -> Result<Option<Req>, String> {
        // a recommended row of a module another row requires says nothing: one hard `Requires`
        if !needs_package(&self.kind) || (self.recommended && !bp.only_recommended(&self.name)) {
            return Ok(None);
        }
        Ok(Some(Req {
            name: module_package(&self.name)?,
            at_least: Some(self.version.clone()),
            kind: if self.recommended {
                ReqKind::Recommends
            } else {
                ReqKind::Requires
            },
        }))
    }
}

impl Requirement for Data {
    /// The package is named by its set kind (`package_set`), the one place that knows it; the version floor must be `x.y.z`.
    fn requirement(&self, _bp: &Blueprint) -> Result<Option<Req>, String> {
        let kind = KINDS
            .iter()
            .find(|k| k.word() == self.kind)
            .ok_or_else(|| {
                format!(
                    "[[data]] {}: the kind {:?} is no set kind",
                    self.name, self.kind
                )
            })?;
        if version_nums(&self.version).is_none() {
            return Err(format!(
                "[[data]] {}: {:?} is no version x.y.z",
                self.name, self.version
            ));
        }
        Ok(Some(Req {
            name: kind.package(&self.name),
            at_least: Some(self.version.clone()),
            kind: ReqKind::Requires,
        }))
    }
}
