//! Pattern: Reconciliation (desired state against actual state) – the plan is what the catalog declares minus what exists.

use fs_kernel_catalogs::software::{Cell, SoftwareCatalog, Version};
use fs_kernel_signing::Digest;

use crate::workshop::Workshop;

/// The released `fs-release` that runs the plan. Bootstrap rule: the LAST RELEASED builder builds the next one; a CI
/// job fetches exactly this version and checks this hash before it runs anything. A build never runs on the
/// builder's own unreleased code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuilderPin {
    /// The released version of `fs-release`.
    pub version: Version,
    /// SHA-256 of its binary for the machine that reads the plan.
    pub digest: Digest,
}

/// One row of the CI matrix: a cell and the kind of machine it needs. The CI file runs `fs-release build --cell <cell>`
/// on `<host>` and knows nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The cell.
    pub cell: Cell,
    /// The runner label, from the cell's toolchain.
    pub host: String,
}

/// What a run has to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// Who builds.
    pub builder: BuilderPin,
    /// The cells to build, in the catalog's order.
    pub rows: Vec<Row>,
    /// Declared cells that cannot be built as declared (`<cell>: <why>`). A plan with findings is red; nothing is
    /// left out silently.
    pub findings: Vec<String>,
}

/// Reconciles: every declared cell that has no artifact yet becomes a row. Cells whose artifact is live or pending
/// are left alone, so the same call after a stopped run yields exactly the rest. No version change, no new cell:
/// a catalog DATA update produces an empty plan and therefore triggers nothing.
///
/// This function is the part that never changes: it asks the catalog and the workshop, and contains no knowledge of
/// any platform, format or destination.
#[must_use]
pub fn reconcile(catalog: &dyn SoftwareCatalog, shop: &Workshop, builder: BuilderPin) -> Plan {
    let mut plan = Plan {
        builder,
        rows: Vec::new(),
        findings: Vec::new(),
    };
    let declarations = catalog.declarations();
    for declaration in &declarations {
        if shop.works.get(&declaration.work.0).is_none() {
            plan.findings.push(format!(
                "{}: unknown kind of work {}",
                declaration.package.as_str(),
                declaration.work.0
            ));
            continue;
        }
        for cell in declaration.cells() {
            let target = match shop.target(&cell.target) {
                Ok(t) => t,
                Err(e) => {
                    plan.findings.push(format!("{cell}: {e:?}"));
                    continue;
                }
            };
            if target.link.modules_need_cells() {
                for module in &declaration.modules {
                    let declared = declarations
                        .iter()
                        .any(|d| &d.package == module && d.targets.contains(&cell.target));
                    if !declared {
                        plan.findings.push(format!(
                            "{cell}: module {} does not declare this target",
                            module.as_str()
                        ));
                    }
                }
            }
            if catalog.artifact(&cell).is_some_and(|a| a.present()) {
                continue;
            }
            let host = target.toolchain.host(&cell.target.arch);
            plan.rows.push(Row { cell, host });
        }
    }
    plan
}
